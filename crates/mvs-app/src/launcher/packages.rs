//! (the fork's own) The launcher's packages: what a `.mvs` file adds to the modded game (a fighter: his data, models,
//! sounds), unpacked into `<data>/packages/<key>/` with `installed.json` (the file's hash) beside its files, and the
//! list of which are on (`<data>/packages.json`), kept in line with the folder as the mods list is. The layer itself
//! is the store's (`mvs_store::bundle::build_layer`, run by the worker's `mods` op): this module says which packages
//! it gets.
//!
//! A `.mvs` file is a zip under a name of its own, so a player does not unzip it: `package.json`, `merge.json` and
//! `<kind>.pack` files, no folders. Every file is the player's, read as untrusted: one that does not read is a note.
//!
//! A runtime package (`package.json`'s `runtime`) holds no packs and never reaches the store. The one runtime is
//! `steam`: Valve's steam_api64.dll, which the game loads ([`steam_dll`], `crate::steam`), taken only when its SHA-256
//! is one of Valve's (`mvs_steam::VALVE_DLL_SHA256`), so a package cannot hand the game other code.

use std::io::Read;
use std::path::{Path, PathBuf};

use mvs_release::zip;
use mvs_store::bundle::{BUNDLE_MANIFEST, BUNDLE_MERGE, Bundle, read_installed};
use sha2::{Digest, Sha256};

/// The folder beside the data folder's store that holds the unpacked packages, and the list's file.
pub const DIR: &str = "packages";
const LIST: &str = "packages.json";
/// The file beside a package's files that names the package file it was unpacked from.
const INSTALLED: &str = "installed.json";
/// A package file is at most this large, and so is each of its files once inflated: this port's bound (a fighter's
/// whole package is under 100 MB).
const MOST: u64 = 4 << 30;

/// One installed package as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub key: String,
    pub name: String,
    pub version: String,
    /// Its package file's SHA-256, lower-case hex.
    pub hash: String,
    pub on: bool,
    /// A runtime package's runtime (`steam`), None for a store package.
    pub runtime: Option<String>,
}

/// The runtime of the Steam package.
pub const STEAM: &str = "steam";

/// The packages folder and its list.
#[derive(Debug)]
pub struct Packages {
    dir: PathBuf,
    file: PathBuf,
    /// The keys turned off (every other installed package is on).
    off: Vec<String>,
    pub list: Vec<Package>,
}

/// A key a folder may carry: lower-case letters, digits, `-` and `_`, 1 to 32 of them.
pub(super) fn good_key(k: &str) -> bool {
    (1..=32).contains(&k.len())
        && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The installed package in `dir`: its bundle and the hash `installed.json` names.
fn read_folder(dir: &Path) -> Option<(mvs_store::bundle::Bundle, String)> {
    let text = std::fs::read_to_string(dir.join(INSTALLED)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let hash = v["hash"].as_str()?.to_owned();
    let p = read_installed(dir, &hash).ok()?;
    Some((p.bundle, hash))
}

impl Packages {
    /// The packages of the data folder `data`, the folder looked at.
    pub fn new(data: &Path) -> Packages {
        let file = data.join(LIST);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let off = v["off"]
            .as_array()
            .map(|a| a.iter().filter_map(|k| k.as_str()).map(str::to_owned).collect())
            .unwrap_or_default();
        let mut p = Packages { dir: data.join(DIR), file, off, list: Vec::new() };
        p.rescan();
        p
    }

    /// The folder looked at again: each folder holding a package that reads, in key order. True when the list
    /// changed.
    pub fn rescan(&mut self) -> bool {
        let mut list = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for ent in rd.flatten() {
                let Ok(key) = ent.file_name().into_string() else { continue };
                if !good_key(&key) || !ent.path().is_dir() {
                    continue;
                }
                let Some((b, hash)) = read_folder(&ent.path()) else { continue };
                if b.key != key {
                    continue;
                }
                let on = !self.off.contains(&key);
                list.push(Package { key, name: b.name, version: b.version, hash, on, runtime: b.runtime });
            }
        }
        list.sort_by(|a, b| a.key.cmp(&b.key));
        let changed = list != self.list;
        self.list = list;
        changed
    }

    fn save(&self) -> std::io::Result<()> {
        let text = serde_json::json!({ "off": self.off }).to_string();
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.file)
    }

    /// The package `key` turned on or off; the list saved.
    pub fn toggle(&mut self, key: &str) -> std::io::Result<()> {
        if !self.list.iter().any(|p| p.key == key) {
            return Ok(());
        }
        if let Some(i) = self.off.iter().position(|k| k == key) {
            self.off.remove(i);
        } else {
            self.off.push(key.to_owned());
        }
        self.rescan();
        self.save()
    }

    /// The package `key`'s unpacked folder deleted (the player's `.mvs` file stays where it was).
    pub fn remove(&mut self, key: &str) -> std::io::Result<()> {
        if !self.list.iter().any(|p| p.key == key) {
            return Ok(());
        }
        std::fs::remove_dir_all(self.dir.join(key))?;
        self.off.retain(|k| k != key);
        self.rescan();
        self.save()
    }

    /// The store packages on: each one's folder and hash (the worker request's `packages`; runtime packages are not
    /// the store's).
    pub fn active(&self) -> Vec<(PathBuf, String)> {
        self.store_on().map(|p| (self.dir.join(&p.key), p.hash.clone())).collect()
    }

    /// The files whose size and time tell the store packages on apart (the launcher's stamp of an apply).
    pub fn stamp_files(&self) -> Vec<PathBuf> {
        self.store_on().map(|p| self.dir.join(&p.key).join(INSTALLED)).collect()
    }

    fn store_on(&self) -> impl Iterator<Item = &Package> {
        self.list.iter().filter(|p| p.on && p.runtime.is_none())
    }

    /// The DLL of the runtime package `runtime` that is on, when one is installed.
    fn runtime_file(&self, runtime: &str, file: &str) -> Option<PathBuf> {
        let p = self.list.iter().find(|p| p.on && p.runtime.as_deref() == Some(runtime))?;
        Some(self.dir.join(&p.key).join(file))
    }
}

/// The Steam package's DLL in the data folder `data`, when one is installed and on (checked again as it is loaded:
/// `mvs_steam::start`).
pub fn steam_dll(data: &Path) -> Option<PathBuf> {
    Packages::new(data).runtime_file(STEAM, mvs_steam::DLL).filter(|f| f.is_file())
}

/// The Steam package written to `out` (a `.mvs` file): Valve's DLL `dll`, checked (`mvs_steam::valve_dll`), and a
/// manifest of the runtime `steam`, its version `version`. Kept apart from the repo, as Valve's file is.
pub fn make_steam(dll: &Path, version: &str, out: &Path) -> Result<(), String> {
    mvs_steam::valve_dll(dll)?;
    let bundle = mvs_store::bundle::Bundle {
        format: mvs_store::bundle::BUNDLE_FORMAT,
        key: STEAM.to_owned(),
        name: "Steam".to_owned(),
        version: version.to_owned(),
        build_id: String::new(),
        kinds: Default::default(),
        packs: Default::default(),
        runtime: Some(STEAM.to_owned()),
    };
    let manifest = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(dll).map_err(|e| format!("{}: {e}", dll.display()))?;
    let entries = [
        zip::Entry { name: BUNDLE_MANIFEST.into(), data: manifest, executable: false },
        zip::Entry { name: BUNDLE_MERGE.into(), data: b"{}".to_vec(), executable: false },
        zip::Entry { name: mvs_steam::DLL.into(), data: bytes, executable: false },
    ];
    std::fs::write(out, zip::write(&entries)?).map_err(|e| format!("{}: {e}", out.display()))
}

/// Why the unpacked package `b` in `part` is refused as to its runtime: a store package holding a DLL, an unknown
/// runtime, a runtime package with packs, a Steam package without Valve's DLL.
fn runtime_fits(b: &mvs_store::bundle::Bundle, part: &Path) -> Result<(), String> {
    let dll = part.join(mvs_steam::DLL);
    match b.runtime.as_deref() {
        None if dll.exists() => Err(format!("it holds {}, which only the Steam package does", mvs_steam::DLL)),
        None => Ok(()),
        Some(r) if r != STEAM => Err(format!("its runtime {r:?} is not one this launcher knows")),
        Some(_) if !b.packs.is_empty() => Err("a runtime package holds no packs".to_owned()),
        Some(_) if !dll.is_file() => Err(format!("it holds no {}", mvs_steam::DLL)),
        Some(_) => mvs_steam::valve_dll(&dll),
    }
}

/// The SHA-256 of the file `p`, lower-case hex.
fn hash_file(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The package file `file` unpacked into the packages folder `dir`: its files checked (plain names of the kinds a
/// package holds, each at most `MOST` inflated), unpacked into a folder of its own and read, then put in the place of
/// the package of its key. Its name and version, or why it was refused.
pub fn install(dir: &Path, file: &Path) -> Result<(String, String), String> {
    let len = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if len > MOST {
        return Err(format!("{} MB is larger than a package can be", len >> 20));
    }
    let entries = zip::entries(file)?;
    let allowed = |n: &str| {
        !n.contains(['/', '\\', ':'])
            && !n.starts_with('.')
            && (n == BUNDLE_MANIFEST || n == BUNDLE_MERGE || n.ends_with(".pack") || n == mvs_steam::DLL)
    };
    if let Some(e) = entries.iter().find(|e| !allowed(&e.name)) {
        return Err(format!("it holds {}, which a package does not", e.name));
    }
    if !entries.iter().any(|e| e.name == BUNDLE_MANIFEST) {
        return Err("it is not a package (no package.json)".to_owned());
    }
    let b = place(dir, file, |part| {
        for e in &entries {
            let mut out = std::fs::File::create(part.join(&e.name)).map_err(|e| e.to_string())?;
            zip::extract_entry(file, e.index, MOST, &mut out)?;
        }
        Ok(())
    })?;
    Ok((b.name, b.version))
}

/// The added character's file `file` (a `.mvschar`, [`super::charmod`]) made into a package of the packages folder
/// `dir` over the store in `store`, the skins that come with it put in the mods folder `mods`. Its name and version,
/// or why it was refused.
pub fn install_char(dir: &Path, mods: &Path, store: &Path, file: &Path) -> Result<(String, String), String> {
    let len = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if len > MOST {
        return Err(format!("{} MB is larger than a character can be", len >> 20));
    }
    let b = place(dir, file, |part| super::charmod::unpack(file, part, store, MOST).map(|_| ()))?;
    super::charmod::move_skins(&dir.join(&b.key), mods).map_err(|e| format!("its skins: {e}"))?;
    Ok((b.name, b.version))
}

/// The package file `file` put in the packages folder `dir`: `fill` writes its files into a folder of its own, which
/// is read, checked and then put in the place of the package of its key. What it says of itself.
fn place(dir: &Path, file: &Path, fill: impl FnOnce(&Path) -> Result<(), String>) -> Result<Bundle, String> {
    let hash = hash_file(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!(".{}.part", &hash[..16]));
    let _ = std::fs::remove_dir_all(&part);
    let unpacked = (|| -> Result<Bundle, String> {
        std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
        fill(&part)?;
        std::fs::write(part.join(INSTALLED), serde_json::json!({ "hash": hash }).to_string())
            .map_err(|e| e.to_string())?;
        let b = read_installed(&part, &hash).map_err(|e| e.to_string())?.bundle;
        if !good_key(&b.key) {
            return Err(format!("its key {:?} is not one a package can have", b.key));
        }
        if let Some(f) = b.packs.values().find(|f| !part.join(f).is_file()) {
            return Err(format!("its {f} is missing"));
        }
        runtime_fits(&b, &part)?;
        Ok(b)
    })();
    let b = match unpacked {
        Ok(b) => b,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&part);
            return Err(e);
        }
    };
    let to = dir.join(&b.key);
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    Ok(b)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mvs-packages-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A package file of the key `key` holding `extra` beside its manifest and patches.
    pub(in crate::launcher) fn package(dir: &Path, key: &str, extra: &str) -> PathBuf {
        runtime_package(dir, key, None, &[(extra, b"x")])
    }

    /// A package file of the key `key`, of the runtime `runtime`, holding `files` (name, bytes; an empty name: none).
    fn runtime_package(dir: &Path, key: &str, runtime: Option<&str>, files: &[(&str, &[u8])]) -> PathBuf {
        let mut bundle = serde_json::json!({
            "format": 1, "key": key, "name": "Tester", "version": "1.0", "buildId": "b", "kinds": {}, "packs": {}
        });
        if let Some(r) = runtime {
            bundle["runtime"] = r.into();
        }
        let mut entries = vec![
            zip::Entry { name: BUNDLE_MANIFEST.into(), data: bundle.to_string().into_bytes(), executable: false },
            zip::Entry { name: BUNDLE_MERGE.into(), data: b"{}".to_vec(), executable: false },
        ];
        for (name, data) in files.iter().filter(|(n, _)| !n.is_empty()) {
            entries.push(zip::Entry { name: (*name).into(), data: data.to_vec(), executable: false });
        }
        let p = dir.join(format!("{key}.mvs"));
        std::fs::write(&p, zip::write(&entries).unwrap()).unwrap();
        p
    }

    #[test]
    fn a_package_installs_switches_and_goes() {
        let data = folder("install");
        let file = package(&data, "tester", "");
        let dir = data.join(DIR);
        assert_eq!(install(&dir, &file).unwrap(), ("Tester".to_owned(), "1.0".to_owned()));
        let mut p = Packages::new(&data);
        assert_eq!(p.list.len(), 1);
        assert!(p.list[0].on);
        assert_eq!(p.list[0].hash, hash_file(&file).unwrap());
        assert_eq!(p.active(), vec![(dir.join("tester"), p.list[0].hash.clone())]);
        p.toggle("tester").unwrap();
        assert!(p.active().is_empty());
        // (the switch is kept across launches)
        assert!(!Packages::new(&data).list[0].on);
        p.toggle("tester").unwrap();
        // (installed again over itself: one package of its key)
        install(&dir, &file).unwrap();
        assert_eq!(Packages::new(&data).list.len(), 1);
        p.remove("tester").unwrap();
        assert!(p.list.is_empty() && !dir.join("tester").exists() && file.is_file());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_file_that_is_no_package_is_refused() {
        let data = folder("refused");
        let dir = data.join(DIR);
        let odd = package(&data, "odd", "sub/inside.pack");
        assert!(install(&dir, &odd).unwrap_err().contains("sub/inside.pack"));
        let text = package(&data, "text", "readme.txt");
        assert!(install(&dir, &text).unwrap_err().contains("readme.txt"));
        let bad_key = package(&data, "Bad Key", "");
        assert!(install(&dir, &bad_key).unwrap_err().contains("key"));
        let not_zip = data.join("plain.mvs");
        std::fs::write(&not_zip, b"not a zip").unwrap();
        assert!(install(&dir, &not_zip).is_err());
        // (nothing half-unpacked is left)
        assert!(std::fs::read_dir(&dir).map_or(true, |mut rd| rd.next().is_none()));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_steam_package_takes_valves_dll_alone_and_stays_out_of_the_store() {
        let data = folder("steam");
        let dir = data.join(DIR);
        let dll = mvs_steam::DLL;
        // (a store package with a DLL, an unknown runtime, a DLL of another hash, no DLL)
        let sneaky = runtime_package(&data, "sneaky", None, &[(dll, b"code")]);
        assert!(install(&dir, &sneaky).unwrap_err().contains("only the Steam package"));
        let odd = runtime_package(&data, "odd", Some("other"), &[]);
        assert!(install(&dir, &odd).unwrap_err().contains("runtime"));
        let fake = runtime_package(&data, "steam", Some(STEAM), &[(dll, b"not Valve's")]);
        assert!(install(&dir, &fake).unwrap_err().contains("is not Valve's"));
        let empty = runtime_package(&data, "steam", Some(STEAM), &[]);
        assert!(install(&dir, &empty).unwrap_err().contains("holds no"));
        assert!(steam_dll(&data).is_none());
        // Valve's own (the local copy: never committed, third_party/steam/README.md)
        let valve = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/steam").join(dll);
        if !valve.is_file() {
            eprintln!("no {} here: the install of Valve's DLL not checked", valve.display());
            let _ = std::fs::remove_dir_all(&data);
            return;
        };
        let real = data.join("steam.mvs");
        make_steam(&valve, "1.62", &real).unwrap();
        assert!(make_steam(&real, "1.62", &data.join("x.mvs")).is_err(), "only Valve's DLL makes one");
        assert_eq!(install(&dir, &real).unwrap(), ("Steam".to_owned(), "1.62".to_owned()));
        let store = package(&data, "tester", "");
        install(&dir, &store).unwrap();
        let mut p = Packages::new(&data);
        assert_eq!(p.list.len(), 2);
        assert_eq!(p.active(), vec![(dir.join("tester"), p.list[1].hash.clone())], "the Steam package is no layer");
        assert_eq!(p.stamp_files(), vec![dir.join("tester").join(INSTALLED)]);
        assert_eq!(steam_dll(&data), Some(dir.join("steam").join(dll)));
        p.toggle("steam").unwrap();
        assert!(steam_dll(&data).is_none(), "off: the game does not load it");
        let _ = std::fs::remove_dir_all(&data);
    }
}
