//! A package's files, as made and as installed: a folder holding `package.json` (its key, name and version, the base
//! store's build and kind versions it was made over), one pack per kind of the entries it adds (`<kind>.pack`, the
//! store's pack format) and `merge.json`, its patches of the base's shared entries (`crate::merge`), by kind and
//! path.
//!
//! [`make`] writes one from two stores of one build: the base, and the base imported with the package's content.
//! [`build_layer`] lays the installed packages over a store as its package layer (`crate::package`): their entries
//! and the shared entries patched, written aside and then swapped in.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::manage::{read_manifest, rename_retried, write_synced};
use crate::merge::{self, Entry, Patch};
use crate::package::{LayerPackage, PACKAGE_FORMAT, PackageManifest, package_dir, write_packages};
use crate::writer::PackWriter;
use crate::{KindRecord, Manifest, Pack, Result, StoreError};

/// `package.json`'s format this code reads and writes.
pub const BUNDLE_FORMAT: u32 = 1;
pub const BUNDLE_MANIFEST: &str = "package.json";
pub const BUNDLE_MERGE: &str = "merge.json";

/// `package.json`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub format: u32,
    /// Its key (lower case, `jason`): one package per key.
    pub key: String,
    /// Its name as the launcher shows it.
    pub name: String,
    pub version: String,
    /// The base store's build it was made over.
    pub build_id: String,
    /// Every kind of that base store, at its version: a store with another set or version is not this package's.
    pub kinds: IndexMap<String, u64>,
    /// The kinds it adds entries to, each with its pack's file name in the folder.
    pub packs: IndexMap<String, String>,
    /// (the fork's own) A runtime package's runtime (`steam`: Valve's Steam DLL, which the game loads): no packs, no
    /// layer; the store never takes it (the launcher's packages leave it out of the layer). None: a store package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
}

/// `merge.json`: by kind, by path, the patch of the base's entry.
pub type Merges = IndexMap<String, IndexMap<String, Patch>>;

fn io(p: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |e| StoreError::Io(p.to_path_buf(), e)
}

fn bad(p: &Path, why: impl Into<String>) -> StoreError {
    StoreError::Format(p.to_path_buf(), why.into())
}

fn manifest_of(dir: &Path) -> Result<Manifest> {
    read_manifest(dir)?.ok_or_else(|| bad(dir, "no store here"))
}

fn open(dir: &Path, m: &Manifest, kind: &str) -> Result<Pack> {
    Pack::open(kind, dir.join(&m.kinds[kind].file))
}

/// What [`make`] wrote: per kind, the entries added and the shared entries patched.
#[derive(Debug, Default)]
pub struct Made {
    pub added: IndexMap<String, usize>,
    pub merged: IndexMap<String, Vec<String>>,
}

/// Writes the package `key` into the empty or missing folder `out`, from the store `base` and the store `with` (the
/// same build and kinds, imported with the package's content): the entries `with` adds, and a patch for each entry
/// it changes. Refused when `with` drops an entry or a kind, changes one that is not JSON (a whole entry or a
/// container's header with no body), or when a patch does not give `with`'s entry back byte for byte.
pub fn make(base: &Path, with: &Path, key: &str, name: &str, version: &str, out: &Path) -> Result<Made> {
    let (mb, mw) = (manifest_of(base)?, manifest_of(with)?);
    if mb.build_id != mw.build_id {
        return Err(bad(with, format!("build {} over a base of build {}", mw.build_id, mb.build_id)));
    }
    let versions = |m: &Manifest| m.kinds.iter().map(|(k, r)| (k.clone(), r.version)).collect::<IndexMap<_, _>>();
    if versions(&mb) != versions(&mw) {
        return Err(bad(with, "not the base's kinds at the base's versions"));
    }
    if out.exists() && std::fs::read_dir(out).map_err(io(out))?.next().is_some() {
        return Err(bad(out, "not empty"));
    }
    std::fs::create_dir_all(out).map_err(io(out))?;
    let mut made = Made::default();
    let mut packs = IndexMap::new();
    let mut merges: Merges = IndexMap::new();
    for kind in mb.kinds.keys() {
        let (pb, pw) = (open(base, &mb, kind)?, open(with, &mw, kind)?);
        if let Some(p) = pb.paths().find(|p| !pw.has(p)) {
            return Err(bad(with, format!("{kind} {p}: dropped (a package only adds)")));
        }
        let mut writer: Option<PackWriter> = None;
        let file = format!("{kind}.pack");
        for p in pw.paths() {
            let bytes = pw.bytes(p)?;
            if !pb.has(p) {
                let w = match &mut writer {
                    Some(w) => w,
                    None => writer.insert(PackWriter::create(&out.join(&file))?),
                };
                w.add(p, pw.content_type(p).unwrap_or("application/octet-stream"), &bytes)?;
                *made.added.entry(kind.clone()).or_default() += 1;
                continue;
            }
            let was = pb.bytes(p)?;
            if was == bytes {
                continue;
            }
            let (Some(eb), Some(ew)) = (Entry::read(&was), Entry::read(&bytes)) else {
                return Err(bad(with, format!("{kind} {p}: changed, and not JSON a patch can give")));
            };
            let patch = merge::diff(eb.json(), ew.json()).expect("unequal bytes of equal JSON");
            let mut check = eb.clone();
            merge::apply(check.json_mut(), &patch).map_err(|e| bad(with, format!("{kind} {p}: {e}")))?;
            if check.write() != bytes {
                return Err(bad(with, format!("{kind} {p}: the patch does not give the entry back byte for byte")));
            }
            merges.entry(kind.clone()).or_default().insert(p.to_owned(), patch);
            made.merged.entry(kind.clone()).or_default().push(p.to_owned());
        }
        if let Some(w) = writer {
            w.finish()?;
            packs.insert(kind.clone(), file);
        }
    }
    let bundle = Bundle {
        format: BUNDLE_FORMAT,
        key: key.to_lowercase(),
        name: name.to_owned(),
        version: version.to_owned(),
        build_id: mb.build_id.clone(),
        kinds: versions(&mb),
        packs,
        runtime: None,
    };
    write_json(&out.join(BUNDLE_MERGE), &merges)?;
    write_json(&out.join(BUNDLE_MANIFEST), &bundle)?;
    Ok(made)
}

fn write_json<T: Serialize>(file: &Path, v: &T) -> Result<()> {
    let text = serde_json::to_vec_pretty(v).map_err(|e| bad(file, e.to_string()))?;
    write_synced(file, &text)
}

/// An installed package: its folder and what it says of itself.
#[derive(Clone, Debug)]
pub struct Installed {
    pub dir: PathBuf,
    pub bundle: Bundle,
    /// The package file's SHA-256 (lower-case hex), what tells two builds of one version apart.
    pub hash: String,
}

/// Reads the installed package in `dir`, the package file's hash `hash`.
pub fn read_installed(dir: &Path, hash: &str) -> Result<Installed> {
    let file = dir.join(BUNDLE_MANIFEST);
    let text = std::fs::read(&file).map_err(io(&file))?;
    let bundle: Bundle = serde_json::from_slice(&text).map_err(|e| bad(&file, e.to_string()))?;
    if bundle.format != BUNDLE_FORMAT {
        return Err(bad(&file, format!("format {} (this reader reads {BUNDLE_FORMAT})", bundle.format)));
    }
    Ok(Installed { dir: dir.to_path_buf(), bundle, hash: hash.to_owned() })
}

/// Why a package does not fit the store `base` names, `None` when it does: another build, or another set of kinds or
/// version of one.
pub fn misfit(b: &Bundle, base: &Manifest) -> Option<String> {
    if b.build_id != base.build_id {
        return Some(format!("made for build {}, the game files are build {}", b.build_id, base.build_id));
    }
    let differ: Vec<&str> = base
        .kinds
        .iter()
        .filter(|(k, r)| b.kinds.get(*k) != Some(&r.version))
        .map(|(k, _)| k.as_str())
        .chain(b.kinds.keys().filter(|k| !base.kinds.contains_key(*k)).map(String::as_str))
        .collect();
    (!differ.is_empty()).then(|| format!("made for other versions of {}", differ.join(", ")))
}

/// Whether the package layer of the store in `dir` is the one `packages` (each one's key and package file hash) make
/// over the store as it is now: built from exactly them over the base's packs. None: no layer.
pub fn layer_is(dir: &Path, packages: &[(String, String)]) -> bool {
    let layer = package_dir(dir);
    if packages.is_empty() {
        return !layer.exists();
    }
    let (Ok(Some(m)), Ok(base)) = (crate::package::read_packages(&layer), manifest_of(dir)) else { return false };
    let mut want: Vec<(&str, &str)> = packages.iter().map(|(k, h)| (k.as_str(), h.as_str())).collect();
    let mut have: Vec<(&str, &str)> = m.packages.iter().map(|p| (p.key.as_str(), p.hash.as_str())).collect();
    want.sort_unstable();
    have.sort_unstable();
    m.current_for(&base) && want == have
}

/// Lays `packages` (each key once) over the store in `dir` as its package layer: per kind, one pack of their added
/// entries and the base's shared entries with every package's patch laid on, in key order. Written to
/// `packages.tmp` and swapped in, so a build cut short leaves the last layer. No packages: the layer is deleted.
/// Refused, with the layer left as it was, when a package does not fit the store, two give one path, an entry it adds
/// is the base's, or a patch does not fit.
pub fn build_layer(dir: &Path, packages: &[Installed]) -> Result<Option<PackageManifest>> {
    let base = manifest_of(dir)?;
    let layer = package_dir(dir);
    if packages.is_empty() {
        if layer.exists() {
            std::fs::remove_dir_all(&layer).map_err(io(&layer))?;
        }
        return Ok(None);
    }
    let mut packages: Vec<&Installed> = packages.iter().collect();
    packages.sort_by(|a, b| a.bundle.key.cmp(&b.bundle.key));
    for w in packages.windows(2) {
        if w[0].bundle.key == w[1].bundle.key {
            return Err(bad(&w[1].dir, format!("two packages {}", w[1].bundle.key)));
        }
    }
    for p in &packages {
        if let Some(why) = misfit(&p.bundle, &base) {
            return Err(bad(&p.dir, format!("{}: {why}", p.bundle.name)));
        }
    }
    let mut merges: Vec<Merges> = Vec::new();
    for p in &packages {
        let file = p.dir.join(BUNDLE_MERGE);
        let text = std::fs::read(&file).map_err(io(&file))?;
        merges.push(serde_json::from_slice(&text).map_err(|e| bad(&file, e.to_string()))?);
    }

    let tmp = dir.join(format!("{}.tmp", crate::package::PACKAGE_DIR));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp).map_err(io(&tmp))?;
    }
    std::fs::create_dir_all(&tmp).map_err(io(&tmp))?;
    let mut kinds: IndexMap<String, KindRecord> = IndexMap::new();
    let mut merged: IndexMap<String, Vec<String>> = IndexMap::new();
    for (kind, rec) in &base.kinds {
        let shared: Vec<(&str, &Patch)> =
            merges.iter().filter_map(|m| m.get(kind)).flat_map(|m| m.iter().map(|(p, q)| (p.as_str(), q))).collect();
        let adds: Vec<(&Installed, &String)> =
            packages.iter().filter_map(|p| Some((*p, p.bundle.packs.get(kind)?))).collect();
        if shared.is_empty() && adds.is_empty() {
            continue;
        }
        let bp = Pack::open(kind, dir.join(&rec.file))?;
        let file = format!("{kind}.pack");
        let mut w = PackWriter::create(&tmp.join(&file))?;
        let mut seen: IndexMap<String, &str> = IndexMap::new();
        for (p, f) in &adds {
            let pp = Pack::open(kind, p.dir.join(f))?;
            for path in pp.paths() {
                if bp.has(path) {
                    return Err(bad(&p.dir, format!("{kind} {path}: the game's own entry (a package only adds)")));
                }
                if let Some(other) = seen.insert(path.to_owned(), &p.bundle.key) {
                    return Err(bad(&p.dir, format!("{kind} {path}: given by {other} too")));
                }
                w.add(path, pp.content_type(path).unwrap_or("application/octet-stream"), &pp.bytes(path)?)?;
            }
        }
        let mut paths: Vec<&str> = shared.iter().map(|(p, _)| *p).collect();
        paths.sort_unstable();
        paths.dedup();
        for path in paths {
            let was = bp.bytes(path)?;
            let mut e = Entry::read(&was).ok_or_else(|| bad(dir, format!("{kind} {path}: not JSON a patch fits")))?;
            for (p, m) in packages.iter().zip(&merges) {
                if let Some(q) = m.get(kind).and_then(|m| m.get(path)) {
                    merge::apply(e.json_mut(), q)
                        .map_err(|why| bad(&p.dir, format!("{kind} {path}: {why}: the package does not fit")))?;
                }
            }
            w.add(path, bp.content_type(path).unwrap_or("application/octet-stream"), &e.write())?;
            merged.entry(kind.clone()).or_default().push(path.to_owned());
        }
        let s = w.finish()?;
        kinds.insert(
            kind.clone(),
            KindRecord {
                version: rec.version,
                file,
                entries: s.entries,
                bytes: s.bytes,
                failed: 0,
                partial: false,
                reads: IndexMap::new(),
            },
        );
    }
    let m = PackageManifest {
        format: PACKAGE_FORMAT,
        build_id: base.build_id.clone(),
        packages: packages
            .iter()
            .map(|p| LayerPackage {
                key: p.bundle.key.clone(),
                version: p.bundle.version.clone(),
                hash: p.hash.clone(),
            })
            .collect(),
        base: base.kinds.iter().map(|(k, r)| (k.clone(), r.file.clone())).collect(),
        kinds,
        merged,
    };
    write_packages(&tmp, &m)?;
    // the swap: the old layer aside, the new one in, the old one gone
    let old = dir.join(format!("{}.old", crate::package::PACKAGE_DIR));
    if old.exists() {
        std::fs::remove_dir_all(&old).map_err(io(&old))?;
    }
    if layer.exists() {
        rename_retried(&layer, &old).map_err(io(&layer))?;
    }
    rename_retried(&tmp, &layer).map_err(io(&tmp))?;
    if old.exists() {
        let _ = std::fs::remove_dir_all(&old);
    }
    Ok(Some(m))
}
