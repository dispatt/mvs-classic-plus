//! (the fork's own) Added characters: a `.mvschar` file, as sycaustik's MVS Classic mod installer writes one
//! (<https://github.com/sycaustik/classic-mod-installer>, MIT), made into a package of this launcher's
//! ([`super::packages`]), so that its row, its switch, its part of the online id and its place beside other packages
//! are a package's.
//!
//! A `.mvschar` is a zip: `charmod.json`, `packs/<kind>.pack` and the skins that come with it
//! (`skins/<name>.mvsskins`, kept in the mods folder as any). Its packs hold the character's own entries, and whole
//! copies of the entries every fighter shares (the menu's and the match HUD's lists, the podium, the init bank) as
//! the version it was made on had them. A package only adds: of a shared entry the character's own rows are taken,
//! as a patch of this store's entry, and nothing else of the copy; an entry in this store already is left out when
//! it is the same and refused when it is not. The entries in a folder of an earlier bind version go to this store's.
//!
//! The file is the player's, read as untrusted: it holds data alone, and one that does not fit is refused.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use mvs_release::zip;
use mvs_store::bundle::{BUNDLE_FORMAT, BUNDLE_MANIFEST, BUNDLE_MERGE, Bundle, Merges};
use mvs_store::merge::{self, Entry, J};
use mvs_store::writer::PackWriter;
use mvs_store::{Pack, Store};
use serde::Deserialize;

/// The files' extension.
pub const EXT: &str = "mvschar";
const MANIFEST: &str = "charmod.json";
const FORMAT: u64 = 1;
/// The kinds whose entries lie in a folder of their bind version (`/Ui/b33o11t1i1/menu.menu`), with the folder it is
/// in.
const BOUND: [(&str, &str); 4] =
    [("fighter", "/Fighter/"), ("menuscene", "/MenuScene/"), ("ui", "/Ui/"), ("particles", "/Particles/")];
const INDEX: &str = "/GameData/Index.Index";
const BOTS: &str = "/GameData/BotTrees.BotTrees";
const INIT_BANK: &str = "/Game/WwiseAudio/InitBank.InitBank";
/// BaseFighter's own bot subtrees (the import's `BASE_FIGHTER_INJECTIONS`, tags lower-cased), which a character with
/// no bot data of its own plays by.
const BOT_BASE: [(&str, &str); 9] = [
    ("ai.custommovetotargetlogic", "Close_MoveToTargetAI"),
    ("ai.customrecovery", "DefaultRecovery_AI"),
    ("ai.custommeleecombo", "MeleeComboSubtree"),
    ("ai.customdodge", "DodgeSubtree"),
    ("ai.customhitsafe", "HitSafeSubtree"),
    ("ai.customtargetaboveonplatform", "AboveOnPlatformSubtree"),
    ("ai.customvictory", "DefaultVictorySubtree"),
    ("ai.customairmelee", "AirMeleeSubtree"),
    ("ai.customdownspike", "DefaultDownSpike"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: u64,
    key: String,
    /// When it was made, ms.
    #[serde(default)]
    created_ms: u64,
}

/// Whether the file `p` is one by its name.
pub fn is_char(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// The files of the `.mvschar` `file` unpacked into the empty folder `part` as a package over the store in `store`,
/// and its skins (`.mvsskins` files) into `part`'s `skins` folder. Its key, or why it was refused. Each file is at
/// most `most` bytes unpacked.
pub fn unpack(file: &Path, part: &Path, store: &Path, most: u64) -> Result<Bundle, String> {
    let entries = zip::entries(file)?;
    let raw = part.join("raw");
    let skins = part.join(SKINS);
    for d in [&raw, &skins] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut kinds: Vec<String> = Vec::new();
    for e in &entries {
        let to = match e.name.split('/').collect::<Vec<_>>()[..] {
            [MANIFEST] => raw.join(MANIFEST),
            ["packs", f] if f.strip_suffix(".pack").is_some_and(plain) => {
                kinds.push(f.trim_end_matches(".pack").to_owned());
                raw.join(f)
            }
            ["skins", f] if f.strip_suffix(".mvsskins").is_some_and(skin_name) => skins.join(f),
            _ => return Err(format!("it holds {}, which a character's file does not", e.name)),
        };
        let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
        zip::extract_entry(file, e.index, most, &mut out)?;
    }
    let text = std::fs::read(raw.join(MANIFEST)).map_err(|_| format!("it is not a character (no {MANIFEST})"))?;
    let m: Manifest = serde_json::from_slice(&text).map_err(|e| format!("its {MANIFEST}: {e}"))?;
    if m.format != FORMAT {
        return Err(format!("its format {} is not one this launcher reads", m.format));
    }
    if !super::packages::good_key(&m.key) || mvs_protocol::roster::built_in(&m.key) {
        return Err(format!("its key {:?} is not one an added character can have", m.key));
    }
    let store = Store::open(store).map_err(|e| format!("the game files are not ready yet: {e}"))?;
    let bundle = convert(&raw, &kinds, &m, &store, part)?;
    std::fs::remove_dir_all(&raw).map_err(|e| e.to_string())?;
    Ok(bundle)
}

/// The folder of the unpacked character's own skins.
pub const SKINS: &str = "skins";

/// A pack's kind as a file name.
fn plain(k: &str) -> bool {
    !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase())
}

/// A skin file's name: no path, drive, stream or control characters, and none Windows would change.
fn skin_name(n: &str) -> bool {
    !n.is_empty()
        && !n.starts_with(['.', ' '])
        && n.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')' | '\'' | '&'))
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The package of the character `m` made in `out` from its packs in `raw` over the store `base` (its own entries and
/// the game's, whatever is laid over them).
fn convert(raw: &Path, kinds: &[String], m: &Manifest, store: &Store, out: &Path) -> Result<Bundle, String> {
    let base = store.manifest();
    let mut merges: Merges = IndexMap::new();
    let mut packs = IndexMap::new();
    let mut name = None;
    for kind in kinds {
        let rec = base.kinds.get(kind).ok_or_else(|| format!("its {kind} is not a kind of this version's"))?;
        let own = Pack::open(kind, store.dir().join(&rec.file)).map_err(text)?;
        let file = format!("{kind}.pack");
        let from = raw.join(&file);
        let given = Pack::open(kind, &from).map_err(text)?;
        let rebind = Rebind::of(kind, &own);
        let mut patch = |path: &str, change: &dyn Fn(&mut J) -> Result<(), String>| -> Result<(), String> {
            let was = own.bytes(path).map_err(text)?;
            let entry = Entry::read(&was).ok_or_else(|| format!("{path}: not a list"))?;
            let mut new = entry.json().clone();
            change(&mut new)?;
            if let Some(p) = merge::diff(entry.json(), &new) {
                merges.entry(kind.clone()).or_default().insert(path.to_owned(), p);
            }
            Ok(())
        };
        // the entries it adds, each at its place in this store, and the shared ones' rows
        let mut add: Vec<(&str, String)> = Vec::new();
        for p in given.paths() {
            let to = rebind.path(p);
            if !own.has(&to) {
                add.push((p, to));
                continue;
            }
            // (its own copy of the roster's list: this store's names its fighters by their entries)
            if to == INDEX {
                continue;
            }
            let bytes = given.bytes(p).map_err(text)?;
            let shared = || {
                Entry::read(&bytes).map(|e| e.json().clone()).ok_or_else(|| format!("{p}: not a list its rows are in"))
            };
            match (kind.as_str(), to.rsplit('/').next().unwrap_or(&to)) {
                ("ui", "menu.menu") => {
                    let its = shared()?;
                    name = str_of(at(&its, &["fighters", &m.key, "name"])).map(str::to_owned);
                    patch(&to, &|v| menu_rows(v, &its, &m.key))?;
                }
                ("ui", "hud.hud") => {
                    let its = shared()?;
                    patch(&to, &|v| {
                        for part in ["materials", "textures"] {
                            add_missing(v, &its, &[part], |_, _| true)?;
                        }
                        add_missing(v, &its, &["portraits"], |k, _| k == m.key)
                    })?;
                }
                ("menuscene", "Podium.Podium") => {
                    let its = shared()?;
                    patch(&to, &|v| add_missing(v, &its, &["data", "Podium", "fighters"], |k, _| k == m.key))?;
                }
                ("soundbank", _) if to == INIT_BANK => {
                    let its = shared()?;
                    patch(&to, &|v| add_missing(v, &its, &["events"], |_, _| true))?;
                }
                _ if own.bytes(&to).map_err(text)? == bytes => {}
                _ => return Err(format!("it changes {to}, the game's own")),
            }
        }
        if kind == mvs_data::KIND {
            let mine = mvs_data::path::char(&m.key);
            if add.len() != 1 || add[0].1 != mine {
                return Err("its data is not one character's".to_owned());
            }
            let c: mvs_data::CharData =
                mvs_data::decode(&given.bytes(&mine).map_err(text)?).map_err(|e| format!("its data: {e}"))?;
            if c.custom.is_none() || c.key != m.key {
                return Err("its data is not an added character's".to_owned());
            }
            patch(BOTS, &|v| bot_rows(v, &m.key))?;
        }
        if add.is_empty() {
            continue;
        }
        if add.len() == given.len() && add.iter().all(|(p, to)| p == to) {
            // (nothing of the pack changes)
            drop(given);
            std::fs::rename(&from, out.join(&file)).map_err(text)?;
        } else {
            let mut w = PackWriter::create(&out.join(&file)).map_err(text)?;
            for (p, to) in &add {
                let ty = given.content_type(p).unwrap_or("application/octet-stream");
                w.add(to, ty, &given.bytes(p).map_err(text)?).map_err(text)?;
            }
            w.finish().map_err(text)?;
        }
        packs.insert(kind.clone(), file);
    }
    for need in [mvs_data::KIND, "fighter", "mesh", "animation"] {
        if !packs.contains_key(need) {
            return Err(format!("it holds no {need} of the character's"));
        }
    }
    let bundle = Bundle {
        format: BUNDLE_FORMAT,
        key: m.key.clone(),
        name: name.unwrap_or_else(|| mvs_ui::launcher::words::character_name(&m.key)),
        version: day(m.created_ms),
        build_id: base.build_id.clone(),
        kinds: base.kinds.iter().map(|(k, r)| (k.clone(), r.version)).collect(),
        packs,
        runtime: None,
    };
    std::fs::write(out.join(BUNDLE_MERGE), serde_json::to_vec(&merges).map_err(text)?).map_err(text)?;
    std::fs::write(out.join(BUNDLE_MANIFEST), serde_json::to_vec_pretty(&bundle).map_err(text)?).map_err(text)?;
    Ok(bundle)
}

/// Where a kind's entries go: the folder of this store's bind version, for a kind that has one.
struct Rebind {
    root: Option<&'static str>,
    /// This store's folder in the root (`b33o11t1i1`).
    here: String,
}

impl Rebind {
    fn of(kind: &str, own: &Pack) -> Rebind {
        let root = BOUND.iter().find(|(k, _)| *k == kind).map(|(_, r)| *r);
        let here = root
            .and_then(|r| own.paths().find_map(|p| p.strip_prefix(r)?.split_once('/').map(|(v, _)| v.to_owned())))
            .unwrap_or_default();
        Rebind { root, here }
    }

    fn path(&self, p: &str) -> String {
        let Some(root) = self.root.filter(|_| !self.here.is_empty()) else { return p.to_owned() };
        match p.strip_prefix(root) {
            Some(rest) => match rest.split_once('/') {
                Some((_, rest)) => format!("{root}{}/{rest}", self.here),
                None => p.to_owned(),
            },
            // (an entry named by its object alone)
            None => format!("{root}{}{p}", self.here),
        }
    }
}

// ---- the shared entries' rows

fn at<'a>(v: &'a J, path: &[&str]) -> Option<&'a J> {
    path.iter().try_fold(v, |v, k| match v {
        J::Obj(o) => o.iter().find(|(m, _)| m == k).map(|(_, x)| x),
        _ => None,
    })
}

fn at_mut<'a>(v: &'a mut J, path: &[&str]) -> Option<&'a mut J> {
    path.iter().try_fold(v, |v, k| match v {
        J::Obj(o) => o.iter_mut().find(|(m, _)| m == k).map(|(_, x)| x),
        _ => None,
    })
}

fn str_of(v: Option<&J>) -> Option<&str> {
    match v {
        Some(J::Str(s)) => Some(s),
        _ => None,
    }
}

/// The members of `its` object at `path` that `v`'s has not and `take` takes, after `v`'s own.
fn add_missing(v: &mut J, its: &J, path: &[&str], take: impl Fn(&str, &J) -> bool) -> Result<(), String> {
    let (Some(J::Obj(to)), Some(J::Obj(from))) = (at_mut(v, path), at(its, path)) else {
        return Err(format!("no list {}", path.join("/")));
    };
    for (k, x) in from {
        if take(k, x) && !to.iter().any(|(m, _)| m == k) {
            to.push((k.clone(), x.clone()));
        }
    }
    Ok(())
}

/// The items of `its` array at `path` whose `by` is `key`, after `v`'s own.
fn add_items(v: &mut J, its: &J, path: &[&str], by: &str, key: &str) -> Result<(), String> {
    let (Some(J::Arr(to)), Some(J::Arr(from))) = (at_mut(v, path), at(its, path)) else {
        return Err(format!("no list {}", path.join("/")));
    };
    for x in from.iter().filter(|x| str_of(at(x, &[by])) == Some(key)) {
        if !to.contains(x) {
            to.push(x.clone());
        }
    }
    Ok(())
}

/// The character's rows of the menu's lists.
fn menu_rows(v: &mut J, its: &J, key: &str) -> Result<(), String> {
    for part in ["materials", "textures"] {
        add_missing(v, its, &[part], |_, _| true)?;
    }
    add_missing(v, its, &["fighters"], |k, _| k == key)?;
    add_items(v, its, &["roster"], "fighter", key)?;
    add_missing(v, its, &["perks"], |_, x| str_of(at(x, &["fighter"])) == Some(key))?;
    add_items(v, its, &["cosmetics", "taunt"], "fighter", key)?;
    add_missing(v, its, &["cosmetics", "characters"], |_, x| str_of(at(x, &["key"])) == Some(key))
}

/// The character's bots: BaseFighter's subtrees, those this store has.
fn bot_rows(v: &mut J, key: &str) -> Result<(), String> {
    let Some(J::Obj(trees)) = at(v, &["trees"]) else { return Err("no bot trees".to_owned()) };
    let own = BOT_BASE.iter().filter(|(_, t)| trees.iter().any(|(k, _)| k == t));
    let map = J::Obj(own.map(|(tag, t)| ((*tag).to_owned(), J::Str((*t).to_owned()))).collect());
    let Some(J::Obj(inject)) = at_mut(v, &["inject"]) else { return Err("no bot trees".to_owned()) };
    if !inject.iter().any(|(k, _)| k == key) {
        inject.push((key.to_owned(), map));
    }
    Ok(())
}

/// The day of `ms` since 1970 (UTC), its version on the page: `2026-12-15`.
fn day(ms: u64) -> String {
    // (days to a civil date: H. Hinnant's algorithm, for the days since 1970)
    let z = (ms / 86_400_000) as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// The unpacked character's skins in `part`, moved into the mods folder `mods`: a file there of that name is
/// replaced. Their names.
pub fn move_skins(part: &Path, mods: &Path) -> std::io::Result<Vec<PathBuf>> {
    let from = part.join(SKINS);
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&from) {
        std::fs::create_dir_all(mods)?;
        for e in rd.flatten() {
            let to = mods.join(e.file_name());
            std::fs::rename(e.path(), &to)?;
            out.push(to);
        }
        std::fs::remove_dir_all(&from)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> J {
        merge::parse(s.as_bytes()).unwrap()
    }

    #[test]
    fn a_day_is_written() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(951_782_400_000), "2000-02-29");
        assert_eq!(day(1_797_321_580_314), "2026-12-15");
    }

    #[test]
    fn an_entry_goes_to_this_versions_folder() {
        let r = Rebind { root: Some("/Particles/"), here: "b13o11m2".into() };
        assert_eq!(r.path("/Particles/b11o11m2/A/PS_X.PS_X"), "/Particles/b13o11m2/A/PS_X.PS_X");
        assert_eq!(r.path("/A/PS_Y.PS_Y"), "/Particles/b13o11m2/A/PS_Y.PS_Y");
        let r = Rebind { root: None, here: String::new() };
        assert_eq!(r.path("/A/M.M"), "/A/M.M");
    }

    /// Only the character's rows are taken of a shared list: what else the file's copy differs in stays the game's.
    #[test]
    fn the_menu_takes_the_characters_rows_alone() {
        let base = j(
            r#"{"materials":{"a":"1"},"textures":{},"fighters":{"shaggy":{"n":1}},"roster":[{"fighter":"shaggy"}],
            "perks":{"p":{"fighter":"shaggy"}},"cosmetics":{"taunt":[{"fighter":"shaggy"}],"characters":{}},"promo":[1,2]}"#,
        );
        let its = j(r#"{"materials":{"a":"other","m":"2"},"textures":{},"fighters":{"shaggy":{"n":2},"marcy":{"n":3}},
            "roster":[{"fighter":"marcy"},{"fighter":"shaggy"}],"perks":{"q":{"fighter":"marcy"},"r":{"fighter":"finn"}},
            "cosmetics":{"taunt":[{"fighter":"marcy"}],"characters":{"c":{"key":"marcy"}}},"promo":[1]}"#);
        let mut v = base.clone();
        menu_rows(&mut v, &its, "marcy").unwrap();
        let want = j(r#"{"materials":{"a":"1","m":"2"},"textures":{},"fighters":{"shaggy":{"n":1},"marcy":{"n":3}},
            "roster":[{"fighter":"shaggy"},{"fighter":"marcy"}],"perks":{"p":{"fighter":"shaggy"},"q":{"fighter":"marcy"}},
            "cosmetics":{"taunt":[{"fighter":"shaggy"},{"fighter":"marcy"}],"characters":{"c":{"key":"marcy"}}},"promo":[1,2]}"#);
        assert_eq!(v, want);
        let p = merge::diff(&base, &v).unwrap();
        let mut again = base.clone();
        merge::apply(&mut again, &p).unwrap();
        assert_eq!(again, want);
    }

    #[test]
    fn a_name_that_is_no_plain_file_is_refused() {
        assert!(skin_name("Marshall-Lee") && skin_name("Red (2)"));
        assert!(!skin_name("..") && !skin_name("a:b") && !skin_name("a\\b") && !skin_name(""));
        assert!(plain("ui") && !plain("..") && !plain("A"));
    }

    /// (a player's file and a store: `MVS_CHAR_FILE`, `CONTENT_STORE`) The character is made into a package of the
    /// data folder `MVS_CHAR_OUT`, its skins in the mods folder there.
    #[test]
    #[ignore = "needs a .mvschar file"]
    fn a_real_character_installs() {
        let var = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("{k}")));
        let (file, out) = (var("MVS_CHAR_FILE"), var("MVS_CHAR_OUT"));
        let store = mvs_store::dev_store_dir();
        let dir = out.join(super::super::packages::DIR);
        let got = super::super::packages::install_char(&dir, &out.join("mods"), &store, &file).unwrap();
        println!("{got:?}");
        let list = super::super::packages::Packages::new(&out).list;
        println!("{list:?}");
        assert!(list.iter().any(|p| p.name == got.0 && p.on));
        // (a store of the test's own to lay the data folder's packages over: `MVS_CHAR_LAY`)
        if let Some(lay) = std::env::var_os("MVS_CHAR_LAY") {
            let on = super::super::packages::Packages::new(&out).active();
            mvs_import::mods::apply_packages(Path::new(&lay), &on).unwrap();
            let store = Store::open(&lay).unwrap();
            println!("{:?}", crate::online::glue::held_characters(&store));
            println!("{}", crate::online::glue::store_compat_id(&store));
        }
    }
}
