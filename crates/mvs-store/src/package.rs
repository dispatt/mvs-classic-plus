//! The package layer: the entries of the active packages (a fighter added to the game: his data, models, sounds), in
//! `<store>/packages/`, packs of the store's own format and one manifest (`manifest`) naming the packages it was built
//! from and the base store's packs it was built over. [`crate::Store::open`] lays it over the base, under the mod
//! layer, when it is current for the base's manifest and holds exactly the active packages.
//!
//! Unlike the mod layer it gives every kind, the sim's included, but it only adds: an entry of a path the base has is
//! refused unless the manifest names it in `merged` (a shared list the merge rebuilt with the packages' rows added:
//! the menus, the bot trees' list, the podium). A kind the base does not have is never read from it.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::manage::{rename_retry, write_synced};
use crate::{KindRecord, Manifest, Pack, Result, StoreError};

/// The layer's folder in a store folder.
pub const PACKAGE_DIR: &str = "packages";
/// The layer's manifest's file name in its folder.
pub const PACKAGE_MANIFEST: &str = "manifest";
/// The layer manifest's format this reader reads.
pub const PACKAGE_FORMAT: u32 = 1;

/// One package the layer was built from.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerPackage {
    /// Its key (`jason`): one package per key.
    pub key: String,
    pub version: String,
    /// The package file's SHA-256, lower-case hex.
    pub hash: String,
}

/// `<store>/packages/manifest`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageManifest {
    pub format: u32,
    /// The base store's build.
    pub build_id: String,
    /// The packages, in key order.
    pub packages: Vec<LayerPackage>,
    /// Every kind of the base store when the layer was built, with its pack file (stale once one is not the base's).
    pub base: IndexMap<String, String>,
    /// The layer's own packs, by kind (files in the layer's folder).
    pub kinds: IndexMap<String, KindRecord>,
    /// By kind, the paths of the base's entries the layer gives anew: shared lists with the packages' rows added.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub merged: IndexMap<String, Vec<String>>,
}

impl PackageManifest {
    /// Whether it was built over the base store `base` names now.
    pub fn current_for(&self, base: &Manifest) -> bool {
        self.format == PACKAGE_FORMAT
            && self.build_id == base.build_id
            && self.base.len() == base.kinds.len()
            && base.kinds.iter().all(|(k, r)| self.base.get(k) == Some(&r.file))
    }

    /// The packages' keys, in the layer's order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.packages.iter().map(|p| p.key.as_str())
    }

    /// One line naming the packages exactly (`key@version#hash`, `,` between): what a mod layer built over this one
    /// records, and what tells two package sets apart.
    pub fn id(&self) -> String {
        self.packages.iter().map(|p| format!("{}@{}#{}", p.key, p.version, p.hash)).collect::<Vec<_>>().join(",")
    }

    /// The layer's packs as a store manifest of its folder (what a clean of the folder keeps).
    pub fn as_manifest(&self) -> Manifest {
        Manifest {
            format: crate::STORE_FORMAT,
            build_id: self.build_id.clone(),
            catalog: None,
            catalog_version: None,
            kinds: self.kinds.clone(),
        }
    }

    /// Refuses `layer`, this manifest's pack of `kind`, when it gives a path `base` has that `merged` does not name.
    pub fn check_adds(&self, kind: &str, base: &Pack, layer: &Pack) -> Result<()> {
        let merged = self.merged.get(kind).map_or(&[][..], Vec::as_slice);
        match layer.paths().find(|p| base.has(p) && !merged.iter().any(|m| m == p)) {
            None => Ok(()),
            Some(p) => Err(StoreError::Format(
                layer.path().to_path_buf(),
                format!("the package layer gives the base's {kind} entry {p}: a package only adds"),
            )),
        }
    }
}

/// Which packages the game runs with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Active {
    /// Whatever the layer was built from (the dev tools, and a store with no layer).
    #[default]
    Built,
    /// None: the base alone, the official game.
    None,
    /// Exactly these keys (the launcher's list): a layer built from another set is not read.
    Keys(Vec<String>),
}

impl Active {
    /// Whether a layer built from `m`'s packages is the one asked for.
    pub fn takes(&self, m: &PackageManifest) -> bool {
        match self {
            Active::Built => true,
            Active::None => false,
            Active::Keys(keys) => {
                let mut want: Vec<&str> = keys.iter().map(String::as_str).collect();
                let mut have: Vec<&str> = m.keys().collect();
                want.sort_unstable();
                have.sort_unstable();
                want == have
            }
        }
    }
}

/// The package layer folder of the store in `dir`.
pub fn package_dir(dir: &Path) -> PathBuf {
    dir.join(PACKAGE_DIR)
}

/// The layer manifest in the layer folder `layer`, `None` when there is none; an error when it does not read.
pub fn read_packages(layer: &Path) -> Result<Option<PackageManifest>> {
    let file = layer.join(PACKAGE_MANIFEST);
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(StoreError::Io(file, e)),
    };
    let m: PackageManifest =
        serde_json::from_str(&text).map_err(|e| StoreError::Format(file.clone(), e.to_string()))?;
    if m.format != PACKAGE_FORMAT {
        return Err(StoreError::Format(
            file,
            format!("package layer format {} (this reader reads {PACKAGE_FORMAT})", m.format),
        ));
    }
    Ok(Some(m))
}

/// Writes the layer manifest into the layer folder `layer` (a temp file flushed, then renamed over it).
pub fn write_packages(layer: &Path, m: &PackageManifest) -> Result<()> {
    let text =
        serde_json::to_vec_pretty(m).map_err(|e| StoreError::Format(layer.join(PACKAGE_MANIFEST), e.to_string()))?;
    let tmp = layer.join(format!("{PACKAGE_MANIFEST}.tmp"));
    write_synced(&tmp, &text)?;
    rename_retry(&tmp, &layer.join(PACKAGE_MANIFEST))
}

/// The package layer of the store in `dir` whose base manifest is `base`, when it is there, current and the `active`
/// set: its folder and manifest. Otherwise `None`, with a line on stderr when one was there (the base is the game).
pub fn open_packages(dir: &Path, base: &Manifest, active: &Active) -> Option<(PathBuf, PackageManifest)> {
    if *active == Active::None {
        return None;
    }
    let layer = package_dir(dir);
    match read_packages(&layer) {
        Ok(None) => None,
        Ok(Some(m)) if !m.current_for(base) => {
            eprintln!("store: the package layer in {} is not built over this store: ignored", layer.display());
            None
        }
        Ok(Some(m)) if !active.takes(&m) => {
            eprintln!("store: the package layer holds [{}], not the active packages: ignored", m.id());
            None
        }
        Ok(Some(m)) => Some((layer, m)),
        Err(e) => {
            eprintln!("store: the package layer does not read ({e}): ignored");
            None
        }
    }
}

/// The `PackageManifest::id` of the package layer a store in `dir` with base manifest `base` opens with as built,
/// empty for none: what a mod layer built over that store records.
pub fn built_id(dir: &Path, base: &Manifest) -> String {
    open_packages(dir, base, &Active::Built).map(|(_, m)| m.id()).unwrap_or_default()
}
