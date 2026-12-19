//! Custom fighters: a fork's own characters, built from files the developer exported from another build (FModel's
//! JSON exports, `.psk` / `.psa`, PNG textures) rather than from the beta's paks.
//!
//! Deviation: the port builds every fighter from the beta alone (AGENTS.md "What the game is"); this module adds
//! fighters the beta does not have, for a private fork. With no custom source configured nothing here runs and the
//! store is the beta's.
//!
//! A source is a folder per fighter key (`MVS_CUSTOM_FIGHTERS` = `key=dir;key=dir`, else `content/local.json`'s
//! `"customFighters": {"key": "dir"}`). The fighter's module (a [`CustomFighter`] its program registers) knows its folder's layout and the object paths
//! its assets take in the store; the mesh, skeleton, animation and texture kinds ask [`asset`] before the paks.

pub mod actorx;
pub mod anim;
pub mod cascade;
pub mod effect;
pub mod menu;
pub mod mesh;
pub mod preview;
pub mod texture;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;

use crate::kind::{Cx, KindError};
use crate::kinds::fighter::draws::Draws;
use crate::kinds::skeleton::SkeletonEntry;

/// A custom fighter's own bot trees by name, and the tags (SetDynamicSubtree's) that run them.
pub type BotTrees = (Vec<(String, mvs_data::tables::BtTree)>, Vec<(&'static str, &'static str)>);

/// A fighter of the fork's own, added by its module: what the import asks of it beyond its assets. The import knows
/// no fighter by name; a program that builds one registers its module ([`register`]) before [`configure`].
pub trait CustomFighter: Send + Sync {
    /// Its key (lower case).
    fn key(&self) -> &'static str;
    /// The folder of the build its assets take (`/Game/.../`, no trailing `/`).
    fn root(&self) -> &'static str;
    /// Every asset of its folder `dir`, by object path, into `out`.
    fn assets(&self, dir: &Path, out: &mut IndexMap<String, Asset>) -> Result<(), String>;
    /// What its tables are made of beyond its files (hand-edited tuning): joins the custom stamp, so an edit rebuilds
    /// its entries.
    fn stamp_text(&self) -> &'static [u8] {
        &[]
    }
    /// What the menu and the HUD list of it.
    fn menu(&self, dir: &Path) -> Result<menu::Menu, String>;
    /// Its menu scene previews.
    fn previews(&self, dir: &Path) -> Result<Vec<preview::Preview>, String>;
    /// Its podium values; `mesh_yaw` the podium's preview mesh yaw.
    fn podium(&self, dir: &Path, mesh_yaw: f64) -> Result<mvs_material::menuscene::PodiumFighterSkins, String>;
    /// Its draws (the fighter kind's looks, skin slots and actors).
    fn draws(&self) -> Result<Draws, KindError>;
    /// Its gamedata character entry.
    fn char_entry(&self, cx: &Cx<'_>) -> Result<mvs_data::CharData, KindError>;
    /// Its own bot trees by name, and the tags that run them.
    fn bots(&self) -> BotTrees {
        (Vec::new(), Vec::new())
    }
    /// Its effect shaders.
    fn effect_codes(&self) -> &'static [effect::Code] {
        &[]
    }
    /// A sequence's curves changed as its montage's notifies would (`path` any custom sequence).
    fn anim_curves(&self, _path: &str, _curves: &mut Vec<anim::MetaCurve>) {}
    /// A texture's LOD group where it is not a character's (`path` any custom texture).
    fn texture_group(&self, _path: &str) -> Option<&'static str> {
        None
    }
    /// A Cascade system's export changed before it is bound (`json` any of its systems').
    fn adapt_system(&self, _json: &mut serde_json::Value) {}
}

static REGISTERED: OnceLock<Vec<&'static dyn CustomFighter>> = OnceLock::new();

/// Registers the fighter modules this program has, once, before [`configure`] (later calls are ignored).
pub fn register(fighters: &[&'static dyn CustomFighter]) {
    let _ = REGISTERED.set(fighters.to_vec());
}

fn registered(key: &str) -> Option<&'static dyn CustomFighter> {
    REGISTERED.get()?.iter().copied().find(|f| f.key() == key)
}

/// The configured custom fighters' modules, in the source's order.
pub fn fighters() -> impl Iterator<Item = &'static dyn CustomFighter> {
    source().into_iter().flat_map(|s| s.fighters.keys()).filter_map(|k| registered(k))
}

/// The configured custom fighter `key`'s module.
pub fn fighter(key: &str) -> Option<&'static dyn CustomFighter> {
    is_custom(key).then(|| registered(key)).flatten()
}

/// One custom asset by its object path.
#[derive(Clone, Debug)]
pub enum Asset {
    /// A skeletal mesh: its `.psk`, its slots (name and material object path) by the `.psk`'s material order, the
    /// Skeleton whose bones (and no others) a mesh keeps when no vertex weighs them.
    Mesh { psk: PathBuf, slots: Vec<(String, Option<String>)>, skeleton: String },
    /// A static mesh: its `.pskx`.
    StaticMesh { psk: PathBuf },
    /// A ParticleSystem (Cascade): its FModel JSON export, bound as the beta's own ([`cascade`]).
    System { json: PathBuf },
    /// An effect material drawn with a shader of the fork's own ([`effect`]).
    Effect(effect::Effect),
    /// A Skeleton: its FModel JSON export.
    Skeleton { json: PathBuf },
    /// An AnimSequence: its `.psa`, its JSON export, its Skeleton.
    Anim { psa: PathBuf, json: PathBuf, skeleton: String },
    /// A Texture2D: its PNG and whether it holds colour (sRGB) or data (normals, masks).
    Texture { png: PathBuf, srgb: bool, normal: bool },
    /// A material: a beta material instance (its shaders, its team colouring) with these parameter values over its
    /// own (texture object paths, scalars), the material kind's entry as the template's otherwise.
    Material { template: String, textures: Vec<(String, String)>, scalars: Vec<(String, f64)> },
    /// A Wwise medium (a wem) inside a sound bank's DATA chunk: its bank file, offset and size.
    Medium { bnk: PathBuf, offset: u64, size: u32 },
    /// A Wwise event of the fighter's sound banks: its name and every bank that holds it (its objects are their
    /// items, first copy of an id kept, in this order).
    Event { name: String, banks: Vec<PathBuf> },
}

/// The configured custom fighters: per key its folder, and every asset they give by object path.
#[derive(Debug, Default)]
pub struct Source {
    pub fighters: IndexMap<String, PathBuf>,
    pub assets: IndexMap<String, Asset>,
}

static SOURCE: OnceLock<Option<Arc<Source>>> = OnceLock::new();

/// The folders named by `MVS_CUSTOM_FIGHTERS`, else by `local` (a `content/local.json`'s `customFighters`).
fn configured(local: Option<&Path>) -> IndexMap<String, PathBuf> {
    let mut out = IndexMap::new();
    if let Ok(v) = std::env::var("MVS_CUSTOM_FIGHTERS") {
        for part in v.split(';').filter(|p| !p.trim().is_empty()) {
            if let Some((k, d)) = part.split_once('=') {
                out.insert(k.trim().to_lowercase(), PathBuf::from(d.trim()));
            }
        }
        return out;
    }
    let Some(local) = local else { return out };
    let Ok(text) = std::fs::read_to_string(local) else { return out };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return out };
    if let Some(m) = json.get("customFighters").and_then(|m| m.as_object()) {
        for (k, d) in m {
            if let Some(d) = d.as_str() {
                out.insert(k.to_lowercase(), PathBuf::from(d));
            }
        }
    }
    out
}

/// Sets the run's source once (later calls are ignored): the fighters `MVS_CUSTOM_FIGHTERS` or `local` names, each
/// folder read by its fighter's module. A folder that does not read is an error naming it.
pub fn configure(local: Option<&Path>) -> Result<(), String> {
    if SOURCE.get().is_some() {
        return Ok(());
    }
    let fighters = configured(local);
    let source = if fighters.is_empty() {
        None
    } else {
        let mut s = Source::default();
        for (key, dir) in &fighters {
            match registered(key) {
                Some(f) => f.assets(dir, &mut s.assets)?,
                None => return Err(format!("custom fighters: no fighter module for {key:?}")),
            }
        }
        s.fighters = fighters;
        Some(Arc::new(s))
    };
    let _ = SOURCE.set(source);
    Ok(())
}

/// The run's source, `None` when no custom fighter is configured (or [`configure`] was not called).
pub fn source() -> Option<&'static Source> {
    SOURCE.get().and_then(|s| s.as_deref())
}

/// Whether `key` is a configured custom fighter.
pub fn is_custom(key: &str) -> bool {
    source().is_some_and(|s| s.fighters.contains_key(key))
}

/// The custom asset at `path` (an object path, case kept as the fighter's module writes it).
pub fn asset(path: &str) -> Option<&'static Asset> {
    let s = source()?;
    s.assets.get(path).or_else(|| {
        let l = path.to_lowercase();
        s.assets.iter().find(|(k, _)| k.to_lowercase() == l).map(|(_, v)| v)
    })
}

/// Each configured custom fighter's key and the folder of the build its assets take (`/Game/.../`).
pub fn folders() -> Vec<(&'static str, String)> {
    let Some(s) = source() else { return Vec::new() };
    s.fighters.keys().filter_map(|k| Some((k.as_str(), format!("{}/", registered(k)?.root())))).collect()
}

/// What the menu lists of each configured custom fighter, by key in the source's order.
pub fn menus() -> Result<Vec<(String, menu::Menu)>, KindError> {
    let Some(s) = source() else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (key, dir) in &s.fighters {
        if let Some(f) = registered(key) {
            out.push((key.clone(), f.menu(dir).map_err(failed)?));
        }
    }
    Ok(out)
}

/// Each custom fighter's menu scene previews, by fighter key.
pub fn previews() -> Result<Vec<(String, preview::Preview)>, KindError> {
    let Some(s) = source() else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (key, dir) in &s.fighters {
        if let Some(f) = registered(key) {
            out.extend(f.previews(dir).map_err(failed)?.into_iter().map(|p| (key.clone(), p)));
        }
    }
    Ok(out)
}

/// Each custom fighter's podium values, by fighter key; `mesh_yaw` the podium's preview mesh yaw.
pub fn podiums(mesh_yaw: f64) -> Result<Vec<(String, mvs_material::menuscene::PodiumFighterSkins)>, KindError> {
    let Some(s) = source() else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (key, dir) in &s.fighters {
        if let Some(f) = registered(key) {
            out.push((key.clone(), f.podium(dir, mesh_yaw).map_err(failed)?));
        }
    }
    Ok(out)
}

/// The object paths of every custom asset of one kind.
pub fn paths_of(pick: impl Fn(&Asset) -> bool) -> Vec<String> {
    source().map_or_else(Vec::new, |s| s.assets.iter().filter(|(_, a)| pick(a)).map(|(k, _)| k.clone()).collect())
}

fn failed(e: String) -> KindError {
    KindError::Failed(e)
}

/// A JSON export file, parsed.
pub fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The skeleton kind's entry of a custom Skeleton (its JSON export's ReferenceSkeleton; every bone's retargeting
/// mode Animation: the sequences play on the mesh they were made for).
pub fn skeleton_entry(path: &str, json: &Path) -> Result<SkeletonEntry, KindError> {
    let j = read_json(json).map_err(failed)?;
    let sk = j
        .as_array()
        .and_then(|a| a.iter().find(|o| o.get("Type").and_then(|t| t.as_str()) == Some("Skeleton")))
        .ok_or_else(|| failed(format!("{}: no Skeleton export", json.display())))?;
    let rs = sk.get("ReferenceSkeleton").ok_or_else(|| failed(format!("{}: no ReferenceSkeleton", json.display())))?;
    let info = rs.get("FinalRefBoneInfo").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let pose = rs.get("FinalRefBonePose").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if info.is_empty() || info.len() != pose.len() {
        return Err(failed(format!("{}: {} bones, {} poses", json.display(), info.len(), pose.len())));
    }
    let mut bones = Vec::new();
    let mut parents = Vec::new();
    let mut flat = Vec::new();
    for (b, p) in info.iter().zip(&pose) {
        bones.push(b.get("Name").and_then(|n| n.as_str()).unwrap_or("").to_owned());
        parents.push(b.get("ParentIndex").and_then(serde_json::Value::as_i64).unwrap_or(-1) as i32);
        let f = |o: &str, k: &str| {
            p.get(o).and_then(|v| v.get(k)).and_then(serde_json::Value::as_f64).map_or(0.0, |x| f64::from(x as f32))
        };
        flat.extend([f("Translation", "X"), f("Translation", "Y"), f("Translation", "Z")]);
        flat.extend([f("Rotation", "X"), f("Rotation", "Y"), f("Rotation", "Z"), f("Rotation", "W")]);
        flat.extend([f("Scale3D", "X"), f("Scale3D", "Y"), f("Scale3D", "Z")]);
    }
    let modes = vec!["Animation".to_owned(); bones.len()];
    Ok(SkeletonEntry { path: path.to_owned(), bones, parents, pose: flat, modes })
}

/// The skeleton kind's entry of the custom Skeleton at `path`, read once a run.
pub fn skeleton(path: &str) -> Result<Arc<SkeletonEntry>, KindError> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<String, Arc<SkeletonEntry>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(e) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        return Ok(e.clone());
    }
    let Some(Asset::Skeleton { json }) = asset(path) else {
        return Err(KindError::NotFound(format!("custom: no Skeleton {path}")));
    };
    let e = Arc::new(skeleton_entry(path, json)?);
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_owned(), e.clone());
    Ok(e)
}

/// The face bones (`fml_un_C_Face_att` and under it: the eyes) hang off the COM and every
/// clip keys them still at the bind pose's head height; UE5's post-process graph carries them with the head.
// Deviation: that graph is not exported; their vertices are weighed on the head instead (same bind pose, so the
// skin is unchanged at rest and follows the head in motion).
fn rebind_face(m: &mut actorx::Psk) {
    let idx = |n: &str| m.bones.iter().position(|b| b.name.eq_ignore_ascii_case(n));
    let (Some(face), Some(head)) = (idx("fml_un_C_Face_att"), idx("fml_un_C_head")) else { return };
    let under = |mut i: usize| loop {
        if i == face {
            return true;
        }
        match usize::try_from(m.bones[i].parent) {
            Ok(p) if p != i && p < m.bones.len() => i = p,
            _ => return false,
        }
    };
    let moved: Vec<bool> = (0..m.bones.len()).map(under).collect();
    let head = head as u32;
    for w in &mut m.weights {
        if moved.get(w.bone as usize).copied().unwrap_or(false) {
            w.bone = head;
        }
    }
}

/// The mesh kind's entry of a custom mesh.
pub fn mesh_entry(path: &str) -> Result<Vec<u8>, KindError> {
    if let Some(Asset::StaticMesh { psk }) = asset(path) {
        let m = actorx::read_psk(psk).map_err(failed)?;
        return mesh::static_mesh_entry(path, &m, &[]).map_err(failed);
    }
    let Some(Asset::Mesh { psk, slots, skeleton: skel }) = asset(path) else {
        return Err(KindError::NotFound(format!("custom: no mesh {path}")));
    };
    let mut m = actorx::read_psk(psk).map_err(failed)?;
    if m.bones.is_empty() {
        return Err(failed(format!("{}: no bones", psk.display())));
    }
    rebind_face(&mut m);
    let s = skeleton(skel)?;
    let keep = |b: &str| s.bones.iter().any(|x| x.eq_ignore_ascii_case(b));
    mesh::psk_mesh_entry(path, &m, slots, &keep).map_err(failed)
}

/// The animation kind's entry of a custom sequence.
pub fn anim_entry(path: &str) -> Result<Vec<u8>, KindError> {
    let Some(Asset::Anim { psa, json, skeleton: skel }) = asset(path) else {
        return Err(KindError::NotFound(format!("custom: no sequence {path}")));
    };
    let p = actorx::read_psa(psa).map_err(failed)?;
    let Some(seq) = p.sequences.first() else { return Err(failed(format!("{}: no sequence", psa.display()))) };
    let mut meta = anim::read_meta(&read_json(json).map_err(failed)?, &json.display().to_string()).map_err(failed)?;
    for f in fighters() {
        f.anim_curves(path, &mut meta.curves);
    }
    let s = skeleton(skel)?;
    anim::psa_anim_entry(path, skel, &s.bones, &p.bones, seq, &meta).map_err(failed)
}

/// An object path from a package path: `/Game/A/B` -> `/Game/A/B.B`.
pub fn object_path(package: &str) -> String {
    let name = package.rsplit('/').next().unwrap_or(package);
    format!("{package}.{name}")
}

/// A custom medium's wem bytes; `None` for a path that is no custom medium.
pub fn wem(path: &str) -> Result<Option<Vec<u8>>, KindError> {
    let Some(Asset::Medium { bnk, offset, size }) = asset(path) else { return Ok(None) };
    let bytes = bank_bytes(bnk)?;
    let (Ok(at), Ok(n)) = (usize::try_from(*offset), usize::try_from(*size)) else {
        return Err(failed(format!("{path}: a medium at {offset}")));
    };
    match bytes.get(at..at + n) {
        Some(w) => Ok(Some(w.to_vec())),
        None => Err(failed(format!("{path}: {n} bytes at {at} past the end of {}", bnk.display()))),
    }
}

/// A sound bank file's bytes, read once a run.
fn bank_bytes(bnk: &Path) -> Result<Arc<Vec<u8>>, KindError> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<PathBuf, Arc<Vec<u8>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(b) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(bnk) {
        return Ok(b.clone());
    }
    let b = Arc::new(std::fs::read(bnk).map_err(|e| failed(format!("{}: {e}", bnk.display())))?);
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(bnk.to_owned(), b.clone());
    Ok(b)
}

/// A sound bank's tree and its items' hidden fields (`mvs_uasset`'s bank reader), read once a run.
pub type BankTree = (mvs_uasset::value::Value, Vec<mvs_uasset::natives::wwise_bank::ItemHidden>);

pub fn bank_tree(bnk: &Path) -> Result<Arc<BankTree>, KindError> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<PathBuf, Arc<BankTree>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(bnk) {
        return Ok(t.clone());
    }
    let bytes = bank_bytes(bnk)?;
    let name = bnk.display().to_string();
    let t = mvs_uasset::natives::wwise_bank::read_bank_hidden(&bytes, &name).map_err(|e| failed(e.to_string()))?;
    let t = Arc::new(t);
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(bnk.to_owned(), t.clone());
    Ok(t)
}

/// The texture kind's entry of a custom texture.
pub fn texture_entry(path: &str) -> Result<Vec<u8>, KindError> {
    let Some(Asset::Texture { png, srgb, normal }) = asset(path) else {
        return Err(KindError::NotFound(format!("custom: no texture {path}")));
    };
    texture::png_texture_entry(path, png, *srgb, *normal).map_err(failed)
}

/// A custom texture's cooked size and mip count (as [`texture_entry`] cooks it).
pub fn texture_size(path: &str) -> Result<(u32, u32, usize), KindError> {
    let Some(Asset::Texture { png, .. }) = asset(path) else {
        return Err(KindError::NotFound(format!("custom: no texture {path}")));
    };
    let (_, w, h) = texture::read_png(png).map_err(failed)?;
    let (w, h) = crate::kinds::texture::cook::cooked_size(w, h);
    Ok((w, h, w.max(h).ilog2() as usize + 1))
}

/// The texture LOD group a custom texture samples with (a character's, its normal map's group for a normal map; the
/// UI's for a capture; the effects' for an effect's).
pub fn texture_group(path: &str) -> Option<&'static str> {
    match asset(path)? {
        Asset::Texture { .. } if let Some(g) = fighters().find_map(|f| f.texture_group(path)) => Some(g),
        Asset::Texture { normal, .. } => {
            Some(if *normal { "TEXTUREGROUP_CharacterNormalMap" } else { "TEXTUREGROUP_Character" })
        }
        _ => None,
    }
}

/// The kinds built from custom assets: rebuilt when the custom files change.
pub const STAMPED_KINDS: &[&str] =
    &["mesh", "skeleton", "animation", "texture", "gamedata", "fighter", "particles", "material", "ui", "menuscene"];
/// The kinds built from custom sound banks: rebuilt when the banks change (the stamp's second line), not on every
/// custom change (the sound kind converts every medium of the build).
pub const AUDIO_KINDS: &[&str] = &["sound", "soundbank"];
/// The kinds that hold the effect materials' shaders: rebuilt when those change (the stamp's third line), not on
/// every custom change (the shader kind reads every material of the build).
pub const SHADER_KINDS: &[&str] = &["shader"];
/// The sound converters' version (the custom banks' media and events): raised when their output changes.
pub const AUDIO_VERSION: u32 = 1;

const STAMP_FILE: &str = "custom-fighters.stamp";

/// A stamp of the configured custom fighters' files (each asset's files' paths, sizes and change times; the source
/// module's version), empty when none is configured: a line for every asset, a second for the sound banks' alone
/// ([`AUDIO_KINDS`]), a third for the effect shaders' ([`SHADER_KINDS`]).
pub fn stamp() -> String {
    let Some(s) = source() else { return String::new() };
    format!(
        "{}
{}
{}",
        stamp_of(s, false),
        stamp_of(s, true),
        effect::stamp()
    )
}

fn stamp_of(s: &Source, audio: bool) -> String {
    // FNV-1a over the listing
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for x in b {
            h ^= u64::from(*x);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    };
    if audio {
        eat(&AUDIO_VERSION.to_le_bytes());
    } else {
        eat(&CUSTOM_VERSION.to_le_bytes());
        // Deviation: a fighter's tuning tables are hand-edited for balance; their text joins the stamp so an edit
        // rebuilds the custom entries without a CUSTOM_VERSION bump.
        for f in fighters() {
            eat(f.stamp_text());
        }
    }
    let mut file = |p: &Path| {
        eat(p.to_string_lossy().as_bytes());
        if let Ok(m) = std::fs::metadata(p) {
            eat(&m.len().to_le_bytes());
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            eat(&t.map_or(0, |d| d.as_nanos()).to_le_bytes());
        }
    };
    let sound = |a: &Asset| matches!(a, Asset::Medium { .. } | Asset::Event { .. });
    for (path, a) in s.assets.iter().filter(|(_, a)| !audio || sound(a)) {
        file(Path::new(path));
        match a {
            Asset::Mesh { psk, .. } => file(psk),
            Asset::Skeleton { json } => file(json),
            Asset::Anim { psa, json, .. } => {
                file(psa);
                file(json);
            }
            Asset::Texture { png, .. } => file(png),
            Asset::StaticMesh { psk } => file(psk),
            Asset::System { json } => file(json),
            // (made of the JSON exports and the tables: CUSTOM_VERSION)
            Asset::Effect(_) => {}
            Asset::Material { .. } => {}
            Asset::Medium { bnk, .. } => file(bnk),
            Asset::Event { banks, .. } => banks.iter().for_each(|b| file(b)),
        }
    }
    for dir in s.fighters.values() {
        file(dir);
    }
    let n = s.assets.values().filter(|a| !audio || sound(a)).count();
    format!("{:016x} {n} {}", h, if audio { "sound assets" } else { "assets" })
}

/// The converters' version: raised when a converter's output changes, so a store rebuilds its custom entries.
pub const CUSTOM_VERSION: u32 = 32;

/// What a store was built from other custom files of ([`stamp_changed`]).
#[derive(Clone, Copy, Debug)]
pub struct Changed {
    /// Any custom file.
    pub files: bool,
    /// The sound banks.
    pub audio: bool,
    /// The effect shaders.
    pub shaders: bool,
}

impl Changed {
    /// Whether the kind `id` is built from what changed.
    pub fn kind(self, id: &str) -> bool {
        (self.files && STAMPED_KINDS.contains(&id))
            || (self.audio && AUDIO_KINDS.contains(&id))
            || (self.shaders && SHADER_KINDS.contains(&id))
    }
}

/// Whether the store at `dir` was built from other custom files than `stamp` names.
pub fn stamp_changed(dir: &Path, stamp: &str) -> Changed {
    let was = std::fs::read_to_string(dir.join(STAMP_FILE)).unwrap_or_default();
    let mut was = was.trim().lines();
    let mut now = stamp.lines();
    let mut differs = || was.next().unwrap_or("") != now.next().unwrap_or("");
    Changed { files: differs(), audio: differs(), shaders: differs() }
}

/// Records `stamp` as the store's custom files (none: no stamp file, the store as the beta's alone).
pub fn write_stamp(dir: &Path, stamp: &str) {
    let file = dir.join(STAMP_FILE);
    if stamp.is_empty() {
        if file.is_file() {
            let _ = std::fs::remove_file(file);
        }
    } else {
        let _ = std::fs::write(file, stamp);
    }
}
