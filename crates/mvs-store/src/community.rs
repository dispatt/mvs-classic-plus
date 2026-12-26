//! (the fork's own) Community cosmetics: `.mvsskins` files (skins, taunts, ring-outs and announcers), as sycaustik's
//! MVS Classic mod installer writes them. The reader is ported from it
//! (<https://github.com/sycaustik/classic-mod-installer>, MIT).
//!
//! A file is "MVSKINS1", a u32 length, that much JSON (`{"manifest": ..., "packs": {name: [offset, length]}}`) and the
//! packs, read where they lie. It only adds: an entry the store has already stays the store's, and no kind the match
//! simulation reads is taken from one.
//!
//! The launcher keeps the files in the mods folder and names the ones to load in the store's list ([`LIST`]) before it
//! starts Classic +; it removes the list for Classic. A store with no list loads none.

use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Manifest, Pack, StoreError};

/// The store's list of the cosmetic files on.
pub const LIST: &str = "cosmetics.json";
/// The files' extension.
pub const EXT: &str = "mvsskins";
/// Every added taunt's and ring-out's asset name starts so: online it plays only when every game of the match has the
/// same ones (`mvs_protocol::mods`).
pub const MOD_NAME: &str = "Mod_";
/// The format of the files read.
const FORMAT: u32 = 1;
const MAGIC: &[u8; 8] = b"MVSKINS1";
/// A file's JSON is at most this long (this port's bound: the largest one known is under 40 MB).
const JSON_MOST: u32 = 256 << 20;
/// The kinds a file may add entries to: none the simulation reads.
const KINDS: [&str; 9] =
    ["texture", "material", "skeleton", "mesh", "animation", "menuscene", "sound", "soundbank", "particles"];

/// An added skin's records: its look (the gamedata's), its meshes and slots (the fighter kind's) and its row of the
/// skin picker. All four are of one SkinData asset name.
#[derive(Clone, Debug, Deserialize)]
pub struct SkinVariant {
    pub name: String,
    pub look: Value,
    pub meshes: Value,
    pub slots: Value,
    pub menu: Value,
}

/// A fighter's added taunts: montages and taunt table entries for the gamedata, rows for the menu's catalogue.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct TauntPack {
    pub montages: IndexMap<String, Value>,
    pub table: IndexMap<String, Value>,
    pub menu: Vec<Value>,
}

/// An added announcer: its pack for the gamedata, its row for the menu's catalogue, its events for the InitBank.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Announcer {
    pub pack: Value,
    pub menu: Value,
    pub events: IndexMap<String, Value>,
}

/// An added ring-out: its asset for the gamedata's table, its row for the menu's catalogue, its events for the
/// InitBank.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RingOut {
    pub asset: Value,
    pub menu: Value,
    #[serde(default)]
    pub events: IndexMap<String, Value>,
}

/// One file's contents: the records, and where its packs lie.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cosmetics {
    format: u32,
    build_id: String,
    pub label: String,
    /// The pack's name of each kind.
    packs: IndexMap<String, String>,
    pub fighters: IndexMap<String, Vec<SkinVariant>>,
    #[serde(default)]
    pub materials: IndexMap<String, String>,
    #[serde(default)]
    pub textures: IndexMap<String, Value>,
    /// By character key.
    #[serde(default)]
    pub taunts: IndexMap<String, TauntPack>,
    #[serde(default)]
    pub announcers: Vec<Announcer>,
    /// By asset name.
    #[serde(default)]
    pub ringouts: IndexMap<String, RingOut>,
    /// Each pack's place in the file: its first byte and its length.
    #[serde(skip)]
    parts: IndexMap<String, (u64, u64)>,
}

#[derive(Deserialize)]
struct Head {
    manifest: Cosmetics,
    packs: IndexMap<String, (u64, u64)>,
}

/// What a file adds, counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub skins: usize,
    pub taunts: usize,
    pub ring_outs: usize,
    pub announcers: usize,
}

impl Cosmetics {
    /// The file `path` read and checked (its packs are only located); why it cannot be used otherwise.
    pub fn read(path: &Path) -> Result<Cosmetics, String> {
        let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut start = [0u8; 12];
        file.read_exact(&mut start).map_err(|_| "it is not a cosmetics file".to_string())?;
        if &start[..8] != MAGIC {
            return Err("it is not a cosmetics file".into());
        }
        let length = u32::from_le_bytes([start[8], start[9], start[10], start[11]]);
        if length > JSON_MOST {
            return Err(format!("its list is {length} bytes, more than one can be"));
        }
        let mut json = Vec::new();
        file.take(u64::from(length)).read_to_end(&mut json).map_err(|e| e.to_string())?;
        let head: Head = serde_json::from_slice(&json).map_err(|e| format!("its list does not read ({e})"))?;
        let mut c = Cosmetics { parts: head.packs, ..head.manifest };
        c.check()?;
        c.keep_named();
        Ok(c)
    }

    /// Whether the file was made for the store of `build_id`: its entries fit that build's alone.
    pub fn fits(&self, build_id: &str) -> bool {
        self.build_id == build_id
    }

    pub fn counts(&self) -> Counts {
        Counts {
            skins: self.fighters.values().map(Vec::len).sum(),
            taunts: self.taunts.values().map(|t| t.table.len()).sum(),
            ring_outs: self.ringouts.len(),
            announcers: self.announcers.len(),
        }
    }

    fn check(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("its format is {}, this game reads {FORMAT}", self.format));
        }
        for (kind, name) in &self.packs {
            if !KINDS.contains(&kind.as_str()) {
                return Err(format!("it changes the game's {kind}, which cosmetics cannot"));
            }
            let plain = matches!(Path::new(name).components().collect::<Vec<_>>().as_slice(), [Component::Normal(_)]);
            if !plain || !self.parts.contains_key(name) {
                return Err(format!("its {kind} pack is missing"));
            }
        }
        for v in self.fighters.values().flatten() {
            let named = |r: &Value| r.get("name").and_then(Value::as_str) == Some(v.name.as_str());
            let extra = v.menu.get("isDefault").and_then(Value::as_bool) == Some(false);
            if v.name.is_empty() || !named(&v.look) || !named(&v.menu) || !extra {
                return Err(format!("its skin {:?} is not whole", v.name));
            }
        }
        Ok(())
    }

    /// The taunts and ring-outs whose names lack [`MOD_NAME`] left out: online, a game without the file could not tell
    /// them from its own.
    fn keep_named(&mut self) {
        let mut left = Vec::new();
        let mut keep = |n: &str| {
            let named = n.starts_with(MOD_NAME);
            if !named {
                left.push(n.to_owned());
            }
            named
        };
        self.ringouts.retain(|n, _| keep(n));
        for t in self.taunts.values_mut() {
            t.table.retain(|n, _| keep(n));
            t.menu.retain(|row| {
                let path = row.get("path").and_then(Value::as_str).unwrap_or_default();
                path.rsplit(['.', '/']).next().is_some_and(|n| n.starts_with(MOD_NAME))
            });
        }
        if !left.is_empty() {
            eprintln!("cosmetics {}: left out, not named {MOD_NAME}: {}", self.label, left.join(", "));
        }
    }

    /// The file's pack of `kind`, `at` the file; None: it has none.
    fn pack(&self, at: &Path, kind: &str) -> Option<crate::Result<Pack>> {
        let &(start, length) = self.parts.get(self.packs.get(kind)?)?;
        Some(Pack::open_part(kind, at, start, length))
    }
}

/// The store's list.
#[derive(Debug, Default, Deserialize, Serialize)]
struct List {
    files: Vec<PathBuf>,
}

/// The files the store in `dir` loads; none without a list.
pub fn listed(dir: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read(dir.join(LIST)) else { return Vec::new() };
    match serde_json::from_slice::<List>(&text) {
        Ok(l) => l.files,
        Err(e) => {
            eprintln!("store: {LIST} does not read ({e}): no cosmetics");
            Vec::new()
        }
    }
}

/// Makes `files` the ones the store in `dir` loads; the list is removed for none.
pub fn set_listed(dir: &Path, files: &[PathBuf]) -> crate::Result<()> {
    let to = dir.join(LIST);
    let io = |e| StoreError::Io(to.clone(), e);
    if files.is_empty() {
        return match std::fs::remove_file(&to) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        };
    }
    if listed(dir) == files {
        return Ok(());
    }
    let text = serde_json::to_vec_pretty(&List { files: files.to_vec() })
        .map_err(|e| StoreError::Format(to.clone(), e.to_string()))?;
    let tmp = dir.join(format!("{LIST}.tmp"));
    crate::manage::write_synced(&tmp, &text)?;
    crate::manage::rename_retry(&tmp, &to)
}

/// The listed files of the store in `dir`, `base` its manifest; one that cannot be used is left out with a line on
/// stderr.
pub(crate) fn open(dir: &Path, base: &Manifest) -> Vec<(PathBuf, Cosmetics)> {
    let mut out = Vec::new();
    for path in listed(dir) {
        match Cosmetics::read(&path) {
            Ok(c) if c.fits(&base.build_id) => out.push((path, c)),
            Ok(c) => eprintln!("cosmetics {}: made for build {}, not {}", path.display(), c.build_id, base.build_id),
            Err(e) => eprintln!("cosmetics {}: {e}", path.display()),
        }
    }
    out
}

/// `pack` with the entries of `kind` the `files` add, those it lacks alone.
pub(crate) fn over(mut pack: Pack, files: &[(PathBuf, Cosmetics)], kind: &str) -> Pack {
    for (path, c) in files {
        match c.pack(path, kind) {
            Some(Ok(added)) => pack = pack.with_missing(added),
            Some(Err(e)) => eprintln!("cosmetics {}: {e}", c.label),
            None => {}
        }
    }
    pack
}
