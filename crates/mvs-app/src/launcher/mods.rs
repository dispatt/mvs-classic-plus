//! (the port's own) The launcher's mods: the mods folder (`<data>/mods`) and its list (`<data>/mods.json`), kept in
//! line with the folder by a look each second, the switches and the order the Mods page changes, and the files a
//! player adds (a `.pak`, a `.mvsskins` or a `.mvschar`, or a `.zip` whose files of them are taken out), copied on a
//! thread of their own.
//! The layer itself is the mod import's (`mvs_import::mods`, run by the worker's `mods` op): this module says which
//! paks it gets.
//!
//! Every file here is the player's, read as untrusted: a zip or a pak that does not read is a note, never a panic.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Instant, SystemTime};

use mvs_pak::mods::{ModList, ModReport, display_name, mod_paks, scan};
use mvs_release::zip;
use mvs_ui::launcher::mods::{Applied, GameplayMod, ModFile, ModKind, ModsView, on_count, rows};

use super::charmod::{self, is_char};
use super::cosmetics::{self, is_cosmetics};
use super::packages::{self, Packages};
use mvs_ui::launcher::{Mode, Note, Tone, words as w};

/// (the fork's own) The folder beside the mods folder that keeps the mods removed on the page.
const REMOVED: &str = "mods-removed";
/// The folder is looked at this often, s.
const SCAN_EVERY: f64 = 1.0;
/// A `.pak` added (copied, or taken out of a zip) is at most this large, and a zip's mod files together at most
/// `ZIP_MOST`. The bounds are this port's choice: the largest of the user's test mods is 6.4 MB, and a fighter's
/// whole look with its sounds stays well under 1 GB.
const PAK_MOST: u64 = 2 << 30;
const ZIP_MOST: u64 = 8 << 30;
/// (the fork's own) The same for a `.mvsskins`: the largest known, every skin made so far, is 3.9 GB.
const COSMETICS_MOST: u64 = 8 << 30;
/// The files of a zip left in it that a note names, at most.
const LEFT_NAMED: usize = 8;

/// One file's facts as last seen: its size and time, which a change of tells the layer to be built again.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    file: String,
    bytes: u64,
    modified: Option<SystemTime>,
    relaunch: bool,
}

/// A pak as an apply took it: its path, size and time. Two lists equal: the layer was built from these files as they
/// are.
pub type Stamp = Vec<(PathBuf, u64, Option<SystemTime>)>;

/// The stamp of `paks` as they are now.
pub fn stamp(paks: &[PathBuf]) -> Stamp {
    paks.iter()
        .map(|p| {
            let meta = std::fs::metadata(p).ok();
            (p.clone(), meta.as_ref().map_or(0, std::fs::Metadata::len), meta.and_then(|m| m.modified().ok()))
        })
        .collect()
}

/// The mods folder and its list.
#[derive(Debug)]
pub struct Mods {
    dir: PathBuf,
    file: PathBuf,
    pub list: ModList,
    seen: Vec<Seen>,
    /// The folders inside the mods folder's folders that hold a `.pak` (too deep to be listed).
    deep: Vec<String>,
    report: Option<ModReport>,
    /// What the last add did, and a list that could not be saved.
    notes: Vec<Note>,
    /// The list's or the files' changes so far, and the count the last state answer was asked at: the layer's state
    /// is not known for the changes after it.
    changes: u64,
    answered: u64,
    /// The last apply failed: why.
    pub failed: Option<String>,
    last_scan: Option<Instant>,
    /// The add going on: its files' notes when it is done.
    adding: Option<Receiver<Vec<Note>>>,
    /// (the fork's own) The packages beside the mods (`.mvs` files added here).
    pub packages: Packages,
    /// (the fork's own) The cosmetic files of the mods folder.
    pub cosmetics: cosmetics::Files,
}

/// The `.pak` files of the mods folder and of the folders in it (`Folder/Name.pak`), and the folders one deeper that
/// hold a `.pak`.
fn look(dir: &Path) -> (Vec<Seen>, Vec<String>) {
    let mut seen = Vec::new();
    let mut deep = Vec::new();
    let is_pak = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pak"));
    let paks = |d: &Path, prefix: &str, seen: &mut Vec<Seen>| -> Vec<(String, PathBuf)> {
        let mut folders = Vec::new();
        let Ok(rd) = std::fs::read_dir(d) else { return folders };
        for ent in rd.flatten() {
            let path = ent.path();
            let Ok(name) = ent.file_name().into_string() else { continue };
            let Ok(meta) = ent.metadata() else { continue };
            if meta.is_dir() {
                folders.push((name, path));
            } else if is_pak(&path) {
                let relaunch = ["utoc", "ucas"].iter().any(|ext| path.with_extension(ext).is_file());
                let file = format!("{prefix}{name}");
                seen.push(Seen { file, bytes: meta.len(), modified: meta.modified().ok(), relaunch });
            }
        }
        folders
    };
    for (folder, path) in paks(dir, "", &mut seen) {
        for (inner, ipath) in paks(&path, &format!("{folder}/"), &mut seen) {
            let holds = std::fs::read_dir(&ipath).is_ok_and(|rd| rd.flatten().any(|e| is_pak(&e.path())));
            if holds {
                deep.push(format!("{folder}/{inner}"));
            }
        }
    }
    seen.sort_by_key(|s| s.file.to_lowercase());
    deep.sort_by_key(|n| n.to_lowercase());
    (seen, deep)
}

/// A file's name as the player gave it (the path's last part).
fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl Mods {
    /// The mods of the data folder `data`: its list read (none: every mod on), the folder looked at.
    pub fn new(data: &Path) -> Mods {
        let file = data.join("mods.json");
        let mut m = Mods {
            dir: data.join("mods"),
            list: ModList::load(&file),
            file,
            seen: Vec::new(),
            deep: Vec::new(),
            report: None,
            notes: Vec::new(),
            changes: 0,
            answered: 0,
            failed: None,
            last_scan: None,
            adding: None,
            packages: Packages::new(data),
            cosmetics: cosmetics::Files::new(data),
        };
        m.rescan();
        m.answered = m.changes;
        m
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The count of changes so far, for a state ask to name.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// A state answer asked at the count `at` came in: the changes up to it are known to the layer's state.
    pub fn answered(&mut self, at: u64) {
        self.answered = self.answered.max(at);
    }

    /// The list or a file changed since the state the launcher holds was asked.
    pub fn dirty(&self) -> bool {
        self.changes != self.answered
    }

    fn changed(&mut self) {
        self.changes += 1;
    }

    /// The folder looked at again: the list brought in line (saved when it changed), a file of another size or
    /// time marks the layer as to build. True when something changed.
    pub fn rescan(&mut self) -> bool {
        self.last_scan = Some(Instant::now());
        let (seen, deep) = look(&self.dir);
        // (no change of the layer's: nothing is built from them)
        self.cosmetics.rescan();
        let mut changed = false;
        if scan(&self.dir, &mut self.list, |_| false) {
            changed = true;
            self.save();
        }
        if seen != self.seen {
            changed = true;
        }
        if self.packages.rescan() {
            changed = true;
        }
        if changed {
            self.changed();
        }
        self.seen = seen;
        self.deep = deep;
        changed
    }

    /// The look of each second, and an add that ended; true when the list or a file changed.
    pub fn poll(&mut self) -> bool {
        let mut done = false;
        if let Some(rx) = &self.adding {
            match rx.try_recv() {
                Ok(notes) => {
                    self.notes = notes;
                    done = true;
                }
                Err(TryRecvError::Disconnected) => done = true,
                Err(TryRecvError::Empty) => {}
            }
        }
        if done {
            self.adding = None;
            return self.rescan();
        }
        if self.last_scan.is_none_or(|t| t.elapsed().as_secs_f64() >= SCAN_EVERY) {
            return self.rescan();
        }
        false
    }

    fn save(&mut self) {
        self.notes.retain(|n| n.tone != Tone::Bad || !n.text.starts_with(&w::mods_not_saved("")));
        if let Err(e) = self.list.save(&self.file) {
            self.notes.push(Note::new(w::mods_not_saved(&e.to_string()), Tone::Bad));
        }
    }

    /// The report of the layer in `store`, read again (after an apply).
    pub fn read_report(&mut self, store: &Path) {
        self.report = mvs_import::mods::read_report(store);
    }

    /// The "Use mods" switch set.
    pub fn set_use(&mut self, on: bool) {
        if self.list.use_mods != on {
            self.list.use_mods = on;
            self.changed();
            self.save();
        }
    }

    pub fn toggle_use(&mut self) {
        self.set_use(!self.list.use_mods);
    }

    pub fn toggle(&mut self, file: &str) {
        if let Some(e) = self.list.mods.iter_mut().find(|m| m.file == file) {
            e.on = !e.on;
            self.changed();
            self.save();
        }
    }

    /// The mod `file` moved to the list's place `to` (the last place at most).
    pub fn move_to(&mut self, file: &str, to: usize) {
        let Some(from) = self.list.mods.iter().position(|m| m.file == file) else { return };
        let to = to.min(self.list.mods.len() - 1);
        if from == to {
            return;
        }
        let e = self.list.mods.remove(from);
        self.list.mods.insert(to, e);
        self.changed();
        self.save();
    }

    /// (the fork's own) The mod `file` taken out of the mods folder, with its `.sig`, into REMOVED beside it: nothing
    /// of the player's is deleted. The note says where it is.
    pub fn remove(&mut self, file: &str) {
        if !self.list.mods.iter().any(|m| m.file == file) {
            return;
        }
        let from = self.dir.join(file);
        let kept = self.dir.with_file_name(REMOVED);
        let name = display_name(file);
        self.notes = vec![match put_aside(&from, &kept) {
            Ok(()) => Note::new(w::mod_removed(&name, &kept.display().to_string()), Tone::Plain),
            Err(e) => Note::new(w::mod_not_removed(&name, &e.to_string()), Tone::Bad),
        }];
        self.rescan();
    }

    /// (the fork's own) The package `key` turned on or off.
    pub fn toggle_package(&mut self, key: &str) {
        let name = self.package_name(key);
        if let Err(e) = self.packages.toggle(key) {
            self.notes = vec![Note::new(w::package_not_changed(&name, &e.to_string()), Tone::Bad)];
        }
        self.changed();
    }

    /// (the fork's own) The package `key` taken out of the packages folder.
    pub fn remove_package(&mut self, key: &str) {
        let name = self.package_name(key);
        self.notes = vec![match self.packages.remove(key) {
            Ok(()) => Note::new(w::package_removed(&name), Tone::Plain),
            Err(e) => Note::new(w::package_not_changed(&name, &e.to_string()), Tone::Bad),
        }];
        self.changed();
    }

    fn package_name(&self, key: &str) -> String {
        self.packages.list.iter().find(|p| p.key == key).map_or_else(|| key.to_owned(), |p| p.name.clone())
    }

    /// (the fork's own) The cosmetics file `key` turned on or off.
    pub fn toggle_cosmetics(&mut self, key: &str) {
        if let Err(e) = self.cosmetics.toggle(key) {
            self.notes = vec![Note::new(w::mods_not_saved(&e.to_string()), Tone::Bad)];
        }
    }

    /// (the fork's own) The cosmetics file `key` taken out of the mods folder into REMOVED beside it, as
    /// [`Mods::remove`].
    pub fn remove_cosmetics(&mut self, key: &str) {
        let Some(from) = self.cosmetics.path(key) else { return };
        let name = self.cosmetics.list.iter().find(|f| f.key() == key).map_or_else(String::new, cosmetics::File::name);
        let kept = self.dir.with_file_name(REMOVED);
        self.notes = vec![match put_aside(&from, &kept) {
            Ok(()) => Note::new(w::mod_removed(&name, &kept.display().to_string()), Tone::Plain),
            Err(e) => Note::new(w::mod_not_removed(&name, &e.to_string()), Tone::Bad),
        }];
        self.cosmetics.rescan();
    }

    /// (the fork's own) The cosmetic files Classic + loads: none while the "Use mods" switch is off.
    pub fn cosmetics_on(&self) -> Vec<PathBuf> {
        if self.list.use_mods { self.cosmetics.on() } else { Vec::new() }
    }

    /// (the fork's own) The page's rows of the cosmetic files.
    pub fn cosmetics_rows(&self) -> Vec<GameplayMod> {
        let row = |f: &cosmetics::File| {
            let (adds, refused) = match &f.facts {
                None => (w::COSMETICS_READING.to_owned(), None),
                Some(Ok((_, n))) => (w::cosmetics_adds(n.skins, n.taunts, n.ring_outs, n.announcers), None),
                Some(Err(why)) => (String::new(), Some(w::cosmetics_refused(why))),
            };
            GameplayMod {
                kind: ModKind::Cosmetic,
                name: f.name(),
                key: Some(f.key().to_owned()),
                on: f.on,
                adds,
                size: w::size(f.bytes()),
                refused,
                ..GameplayMod::default()
            }
        };
        self.cosmetics.list.iter().map(row).collect()
    }

    /// (the fork's own) The packages `mode` plays with, for the worker (`ImportRequest::packages`): the ones on in
    /// Classic +, none in Classic. They change the match; the look and sound mods and the cosmetics do not, so both
    /// modes have those.
    pub fn packages_for(&self, mode: Mode) -> Vec<(PathBuf, String)> {
        if mode == Mode::Standard { Vec::new() } else { self.packages.active() }
    }

    /// The stamp of what an apply for `mode` is built from now: the mod paks on and the mode's packages. The same in
    /// both modes with no package on, so a switch between them builds nothing.
    pub fn stamp(&self, mode: Mode) -> Stamp {
        let (mut files, _) = self.paks();
        if mode == Mode::Modded {
            files.extend(self.packages.stamp_files());
        }
        stamp(&files)
    }

    /// Whether `store` has to be built again before `mode` plays: its packages are not the mode's, the list changed
    /// since the state was asked, or the state called the layer `stale`. Not when the last apply that ended well
    /// (`built`) was of the same files, nor with no mods on and no layer to take out.
    pub fn pending(&self, mode: Mode, store: &Path, built: Option<&Stamp>, stale: bool) -> bool {
        // (looked at here, not only in the state: right after a switch the state is still the other mode's)
        let packages = mvs_import::mods::packages_current(store, &self.packages_for(mode));
        if packages && self.paks().0.is_empty() && !mvs_import::mods::layer_dir(store).exists() {
            return false;
        }
        if built.is_some_and(|b| *b == self.stamp(mode)) {
            return false;
        }
        !packages || self.dirty() || stale
    }

    /// (the fork's own) The page's gameplay rows: each installed package, with its switch.
    pub fn package_rows(&self) -> Vec<GameplayMod> {
        self.packages
            .list
            .iter()
            .map(|p| GameplayMod {
                // (a runtime package, Steam's, is a feature of the game, not a fighter)
                kind: match &p.runtime {
                    Some(_) => ModKind::Feature,
                    None if p.key == mvs_data::modded::PACKAGE_KEY => ModKind::Perks,
                    None => ModKind::Character,
                },
                name: p.name.clone(),
                key: Some(p.key.clone()),
                on: p.on,
                version: p.version.clone(),
                ..GameplayMod::default()
            })
            .collect()
    }

    /// The paks the layer is built from now (lowest priority first), and their mods' names.
    pub fn paks(&self) -> (Vec<PathBuf>, Vec<String>) {
        let paks = mod_paks(&self.dir, &self.list);
        let names = paks.iter().map(|p| display_name(&file_name(p))).collect();
        (paks, names)
    }

    /// The files `paths` added to the mods folder (made when missing) on a thread of their own: a `.pak` copied in,
    /// a `.zip`'s `.pak` and `.sig` files taken out; a note says it goes on, the notes of each say what it did when
    /// it is done (`poll`). Not while another add goes on.
    /// `store` is the game's store, which an added character is made to fit.
    pub fn add(&mut self, paths: &[PathBuf], store: &Path) {
        if self.adding.is_some() {
            return;
        }
        let names: Vec<String> = paths.iter().map(|p| file_name(p)).collect();
        self.notes = vec![Note::new(w::mods_adding(&names), Tone::Plain)];
        let (dir, paths, store) = (self.dir.clone(), paths.to_vec(), store.to_path_buf());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(add_files(&dir, &paths, &store));
            // (the packages folder is looked at again when the add ends: `poll`'s rescan)
        });
        self.adding = Some(rx);
    }

    pub fn adding(&self) -> bool {
        self.adding.is_some()
    }

    /// Waits for the add going on and takes it in (tests).
    #[cfg(test)]
    fn finish_add(&mut self) {
        if let Some(rx) = self.adding.take() {
            self.notes = rx.recv().unwrap_or_default();
            self.rescan();
        }
    }

    /// The page's view: `stale` the layer's state answer (the state op's `mods_stale`), `applying` a mods run going
    /// on.
    pub fn view(&self, stale: bool, applying: bool) -> ModsView {
        let files: Vec<ModFile> =
            self.seen.iter().map(|s| ModFile { file: s.file.clone(), bytes: s.bytes, relaunch: s.relaunch }).collect();
        let applied = if applying {
            Applied::Applying
        } else if let Some(why) = &self.failed {
            Applied::Failed(why.clone())
        } else if stale || self.dirty() {
            Applied::Pending
        } else {
            Applied::Current
        };
        let mut notes = self.notes.clone();
        for n in &self.deep {
            notes.push(Note::new(w::deep_pak(n), Tone::Warn));
        }
        ModsView {
            gameplay: Vec::new(),
            use_mods: self.list.use_mods,
            folder: self.dir.display().to_string(),
            rows: rows(&self.list, &files, self.report.as_ref()),
            applied,
            notes,
            on: on_count(&self.list),
        }
    }
}

/// (the fork's own) The mod's file `from` and its `.sig` moved into the folder `kept`, under a name not taken there.
fn put_aside(from: &Path, kept: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(kept)?;
    let stem = from.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let free = (1..).map(|k| if k == 1 { stem.clone() } else { format!("{stem} ({k})") });
    let ext = from.extension().unwrap_or_default().to_string_lossy();
    let to = free.map(|s| kept.join(format!("{s}.{ext}"))).find(|p| !p.exists()).unwrap_or_default();
    std::fs::rename(from, &to)?;
    let sig = from.with_extension("sig");
    if sig.is_file() {
        // (a .sig is never read: one that stays behind does no harm)
        let _ = std::fs::rename(&sig, to.with_extension("sig"));
    }
    Ok(())
}

/// The files `paths` added to the mods folder `dir`; the notes of what each did.
fn add_files(dir: &Path, paths: &[PathBuf], store: &Path) -> Vec<Note> {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return vec![Note::new(w::mod_not_added(&dir.display().to_string(), &e.to_string()), Tone::Bad)];
    }
    let mut notes = Vec::new();
    for p in paths {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        notes.extend(match ext.as_str() {
            "pak" | mvs_store::community::EXT => add_pak(dir, p),
            "zip" => add_zip(dir, p, store),
            charmod::EXT => vec![add_char(dir, p, store, &file_name(p))],
            "mvs" => add_package(&dir.with_file_name(packages::DIR), p),
            _ => vec![Note::new(w::not_a_mod(&file_name(p)), Tone::Warn)],
        });
    }
    notes
}

/// (the fork's own) A package file unpacked into the packages folder `dir`.
fn add_package(dir: &Path, p: &Path) -> Vec<Note> {
    match packages::install(dir, p) {
        Ok((name, version)) => vec![Note::new(w::package_added(&name, &version), Tone::Ok)],
        Err(e) => vec![Note::new(w::mod_not_added(&file_name(p), &e), Tone::Bad)],
    }
}

/// (the fork's own) The character's file `p`, named `name`, made into a package in the packages folder beside the mods
/// folder `dir`.
fn add_char(dir: &Path, p: &Path, store: &Path, name: &str) -> Note {
    match packages::install_char(&dir.with_file_name(packages::DIR), dir, store, p) {
        Ok((name, version)) => Note::new(w::package_added(&name, &version), Tone::Ok),
        Err(e) => Note::new(w::mod_not_added(name, &e), Tone::Bad),
    }
}

/// The size a file named `name` is at most added at.
fn most(name: &str) -> u64 {
    if is_cosmetics(Path::new(name)) { COSMETICS_MOST } else { PAK_MOST }
}

/// A `.pak` or a `.mvsskins` copied into the folder (through a `.part` file, so the folder's look never takes half a
/// file), at most `most` bytes.
fn add_pak(dir: &Path, p: &Path) -> Vec<Note> {
    let name = file_name(p);
    let to = dir.join(&name);
    if same_file(p, &to) {
        return Vec::new();
    }
    match std::fs::metadata(p) {
        Ok(m) if m.len() > most(&name) => {
            return vec![Note::new(w::pak_too_large(&name, &w::size(m.len())), Tone::Bad)];
        }
        Ok(_) => {}
        Err(e) => return vec![Note::new(w::mod_not_added(&name, &e.to_string()), Tone::Bad)],
    }
    let had = to.exists();
    let part = dir.join(format!("{name}.part"));
    match std::fs::copy(p, &part).and_then(|_| replace(&part, &to)) {
        Ok(()) => {
            // (its .sig beside it, when there is one: the beta's own paks carry one; a mod does not need it)
            let sig = p.with_extension("sig");
            if sig.is_file() {
                let _ = std::fs::copy(&sig, to.with_extension("sig"));
            }
            let said = if had { w::mod_replaced(&display_name(&name)) } else { w::mod_added(&display_name(&name)) };
            vec![Note::new(said, Tone::Ok)]
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            vec![Note::new(w::mod_not_added(&name, &e.to_string()), Tone::Bad)]
        }
    }
}

/// A zip's `.pak`, `.sig` and `.mvsskins` files taken out into the folder (by their own names, the zip's folders dropped), their
/// sizes checked against the zip's directory before any is unpacked and again while each inflates; a zip with two of
/// one name is refused whole; the rest of the zip named as left.
fn add_zip(dir: &Path, z: &Path, store: &Path) -> Vec<Note> {
    let zip_name = file_name(z);
    let entries = match zip::entries(z) {
        Ok(e) => e,
        Err(e) => return vec![Note::new(w::mod_not_added(&zip_name, &e), Tone::Bad)],
    };
    let mut take: Vec<(usize, String, u64)> = Vec::new();
    let mut left: Vec<String> = Vec::new();
    let mut notes = Vec::new();
    for e in entries {
        let last = e.name.rsplit(['/', '\\']).next().unwrap_or(&e.name).to_string();
        let ext = Path::new(&last).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        // (a name the zip could not unpack safely is left: zip::parts refuses `..`, drives and the like)
        let safe = zip::parts(&e.name).is_ok() && !last.is_empty();
        if !safe || !["pak", "sig", mvs_store::community::EXT, charmod::EXT].contains(&ext.as_str()) {
            left.push(e.name);
        } else if take.iter().any(|(_, l, _)| l.eq_ignore_ascii_case(&last)) {
            // (two entries that would land on one file: which one is the mod is not known)
            return vec![Note::new(w::zip_twins(&zip_name, &last), Tone::Bad)];
        } else if e.size > most(&last) {
            notes.push(Note::new(w::zip_too_large(&last, &w::size(e.size)), Tone::Bad));
        } else {
            take.push((e.index, last, e.size));
        }
    }
    let is_mod = |l: &str| l.to_lowercase().ends_with(".pak") || is_cosmetics(Path::new(l)) || is_char(Path::new(l));
    if !take.iter().any(|(_, l, _)| is_mod(l)) {
        notes.push(Note::new(w::zip_no_pak(&zip_name), Tone::Warn));
        return notes;
    }
    let total: u64 = take.iter().map(|t| t.2).sum();
    if total > ZIP_MOST {
        notes.push(Note::new(w::zip_total_too_large(&zip_name, &w::size(total)), Tone::Bad));
        return notes;
    }
    for (index, last, size) in &take {
        let to = dir.join(last);
        let had = to.exists();
        let part = dir.join(format!("{last}.part"));
        let done = std::fs::File::create(&part)
            .map_err(|e| e.to_string())
            .and_then(|mut f| zip::extract_entry(z, *index, *size, &mut f));
        // (a character is made into a package, its file not kept)
        if done.is_ok() && is_char(Path::new(last)) {
            notes.push(add_char(dir, &part, store, last));
            let _ = std::fs::remove_file(&part);
            continue;
        }
        let done = done.and_then(|()| replace(&part, &to).map_err(|e| e.to_string()));
        match done {
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                notes.push(Note::new(w::mod_not_added(last, &e), Tone::Bad));
            }
            Ok(()) if is_mod(last) => {
                let n = display_name(last);
                notes.push(Note::new(if had { w::mod_replaced(&n) } else { w::mod_added(&n) }, Tone::Ok));
            }
            Ok(()) => {}
        }
    }
    if !left.is_empty() {
        let mut named: Vec<String> = left.iter().take(LEFT_NAMED).cloned().collect();
        if left.len() > LEFT_NAMED {
            named.push("\u{2026}".into());
        }
        notes.push(Note::new(w::zip_left(&named), Tone::Plain));
    }
    notes
}

/// Whether two paths name one file (a pak added from the mods folder itself).
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `part` renamed over `to` (a file there replaced in one step); when that fails the old file stays.
fn replace(part: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(part, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mvs-launcher-mods-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A zip of stored entries (no compression), each its name and bytes.
    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let mut c = flate2::Crc::new();
            c.update(data);
            let crc = c.sum();
            let at = out.len() as u32;
            let n = name.len() as u16;
            let len = data.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&n.to_le_bytes());
            central.extend_from_slice(&[0; 12]);
            central.extend_from_slice(&at.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let (cd_at, cd_len, count) = (out.len() as u32, central.len() as u32, entries.len() as u16);
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    /// A removed mod and its `.sig` go to the folder beside, a second of the same name under a name of its own; a
    /// name not in the list moves nothing.
    #[test]
    fn a_removed_mod_is_kept_beside_the_folder() {
        let data = std::env::temp_dir().join(format!("mvs-mod-remove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(data.join("mods")).unwrap();
        for text in ["first", "second"] {
            std::fs::write(data.join("mods/A.pak"), text).unwrap();
            std::fs::write(data.join("mods/A.sig"), text).unwrap();
            let mut m = Mods::new(&data);
            m.remove("../mods.json");
            assert_eq!(m.list.mods.len(), 1);
            m.remove("A.pak");
            assert!(m.list.mods.is_empty());
        }
        let kept = |f: &str| std::fs::read_to_string(data.join("mods-removed").join(f)).unwrap();
        assert_eq!((kept("A.pak"), kept("A (2).pak")), ("first".into(), "second".into()));
        assert_eq!((kept("A.sig"), kept("A (2).sig")), ("first".into(), "second".into()));
        std::fs::remove_dir_all(&data).unwrap();
    }

    /// The folder's look adds a mod dropped in (on, last), and one in a folder of its own; the switches and the
    /// order are saved to mods.json and read back; a mod taken out of the folder leaves the list; a mod too deep is
    /// named.
    #[test]
    fn the_list_follows_the_folder_and_is_saved() {
        let data = temp("list");
        let mut m = Mods::new(&data);
        assert!(m.list.mods.is_empty() && m.view(false, false).applied == Applied::Current);
        std::fs::create_dir_all(m.dir().join("shrek/inner")).unwrap();
        std::fs::write(m.dir().join("Luffy_P.pak"), b"luffy").unwrap();
        std::fs::write(m.dir().join("Sonic_Pv3.5.pak"), b"sonic").unwrap();
        std::fs::write(m.dir().join("shrek/ShrekV2_P.pak"), b"shrek").unwrap();
        std::fs::write(m.dir().join("shrek/inner/deep.pak"), b"deep").unwrap();
        let at = m.changes();
        assert!(m.rescan());
        assert_eq!(m.list.mods.len(), 3);
        assert_eq!(m.view(false, false).applied, Applied::Pending);
        // a state asked before the change does not clear it; one asked after it does
        m.answered(at);
        assert!(m.dirty());
        m.answered(m.changes());
        assert!(!m.dirty() && m.view(false, false).applied == Applied::Current);
        m.toggle("Luffy_P.pak");
        assert!(m.dirty());
        m.move_to("Sonic_Pv3.5.pak", 0);
        let back = ModList::load(&data.join("mods.json"));
        assert_eq!(
            back.mods.iter().map(|e| (e.file.as_str(), e.on)).collect::<Vec<_>>(),
            [("Sonic_Pv3.5.pak", true), ("Luffy_P.pak", false), ("shrek/ShrekV2_P.pak", true)]
        );
        let (paks, names) = m.paks();
        assert_eq!(names, ["Sonic_Pv3.5", "ShrekV2"]);
        assert_eq!(paks[1], m.dir().join("shrek").join("ShrekV2_P.pak"));
        let v = m.view(false, false);
        assert_eq!(v.rows[2].name, "ShrekV2");
        assert!(v.notes.iter().any(|n| n.text == w::deep_pak("shrek/inner")));
        // a file changed in place changes its stamp
        let before = stamp(&paks);
        std::fs::write(&paks[0], b"sonic, newer").unwrap();
        assert_ne!(stamp(&paks), before);
        m.set_use(false);
        assert!(m.paks().0.is_empty() && m.view(false, false).on == 0);
        assert!(!ModList::load(&data.join("mods.json")).use_mods);
        std::fs::remove_file(m.dir().join("Luffy_P.pak")).unwrap();
        m.rescan();
        assert_eq!(m.view(false, false).rows.len(), 2);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A cosmetics file that reads, of one ring-out.
    fn cosmetics_file() -> Vec<u8> {
        let head = br#"{"manifest":{"format":1,"buildId":"b1","label":"Ring","packs":{},"fighters":{},
            "ringouts":{"Mod_R":{"asset":{},"menu":{}}}},"packs":{}}"#;
        let mut good = b"MVSKINS1".to_vec();
        good.extend_from_slice(&(head.len() as u32).to_le_bytes());
        good.extend_from_slice(head);
        good
    }

    /// What the mods op leaves in `store` for `mode`: its packages' layer, and a layer of the mods on over it.
    fn apply(m: &Mods, mode: Mode, store: &Path) {
        use mvs_store::layer::{LAYER_FORMAT, LayerManifest, LayerMod, layer_dir, write_layer};
        mvs_import::mods::apply_packages(store, &m.packages_for(mode)).unwrap();
        let layer = layer_dir(store);
        let _ = std::fs::remove_dir_all(&layer);
        let paks = m.paks().0;
        if paks.is_empty() {
            return;
        }
        std::fs::create_dir_all(&layer).unwrap();
        let base = mvs_store::manage::read_manifest(store).unwrap().unwrap();
        let line = |p: &PathBuf| {
            let (bytes, hash) = mvs_pak::mods::hash_file(p).unwrap();
            LayerMod { file: file_name(p), bytes, hash, modified: 0 }
        };
        let manifest = LayerManifest {
            format: LAYER_FORMAT,
            build_id: base.build_id.clone(),
            mods: paks.iter().map(line).collect(),
            base: Default::default(),
            kinds: Default::default(),
            packages: mvs_store::package::built_id(store, &base),
        };
        write_layer(&layer, &manifest).unwrap();
    }

    /// Classic has the look mods and the cosmetics as Classic + does, and never a package. With no package on, a
    /// switch between them builds nothing; with one, each switch asks for one apply, and none after it, in this
    /// launcher or the next one started. "Use mods" off takes the looks out of both.
    #[test]
    fn classic_plays_the_look_mods_and_drops_the_packages() {
        use mvs_import::mods::{mods_current, packages_current};
        let data = temp("modes");
        let store = data.join("store");
        std::fs::create_dir_all(&store).unwrap();
        let base = mvs_store::Manifest {
            format: mvs_store::STORE_FORMAT,
            build_id: "b".into(),
            catalog: None,
            catalog_version: None,
            kinds: Default::default(),
        };
        mvs_store::manage::write_manifest(&store, &base).unwrap();
        std::fs::create_dir_all(data.join("mods")).unwrap();
        std::fs::write(data.join("mods/Look_P.pak"), b"look").unwrap();
        std::fs::write(data.join("mods/taunts.mvsskins"), cosmetics_file()).unwrap();
        // (the state op's answer)
        let stale =
            |m: &Mods, mode| !packages_current(&store, &m.packages_for(mode)) || !mods_current(&store, &m.paks().0);
        let asks = |m: &Mods, mode, built: Option<&Stamp>| m.pending(mode, &store, built, stale(m, mode));

        // look mods alone: one apply, then both modes play them
        let mut m = Mods::new(&data);
        m.cosmetics.finish_reading();
        assert_eq!((m.paks().0.len(), m.cosmetics_on().len()), (1, 1));
        assert!(asks(&m, Mode::Standard, None) && asks(&m, Mode::Modded, None));
        apply(&m, Mode::Standard, &store);
        assert!(!asks(&m, Mode::Standard, None) && !asks(&m, Mode::Modded, None));
        assert_eq!(m.stamp(Mode::Standard), m.stamp(Mode::Modded));

        // a character on: Classic + asks for it, Classic does not
        let file = packages::tests::package(&data, "tester", "");
        packages::install(&data.join(packages::DIR), &file).unwrap();
        m.rescan();
        m.answered(m.changes());
        assert!(m.packages_for(Mode::Standard).is_empty() && m.packages_for(Mode::Modded).len() == 1);
        assert!(!asks(&m, Mode::Standard, None) && asks(&m, Mode::Modded, None));
        for (mode, other) in [(Mode::Modded, Mode::Standard), (Mode::Standard, Mode::Modded)] {
            apply(&m, mode, &store);
            let built = m.stamp(mode);
            assert!(!asks(&m, mode, Some(&built)) && !asks(&m, mode, None), "{mode:?} asks again");
            assert!(asks(&m, other, Some(&built)), "{other:?} would play {mode:?}'s packages");
            // (pressed at once after the switch, with the state still the last mode's)
            assert!(m.pending(other, &store, Some(&built), false));
            assert!(mods_current(&store, &m.paks().0), "{mode:?} has the look mods");
            assert_eq!(packages_current(&store, &[]), mode == Mode::Standard);
        }

        // "Use mods" off: no looks and no cosmetics in either
        m.set_use(false);
        assert!(m.paks().0.is_empty() && m.cosmetics_on().is_empty());
        assert!(asks(&m, Mode::Standard, None));
        apply(&m, Mode::Standard, &store);
        assert!(!asks(&m, Mode::Standard, None));
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A cosmetics file, added alone or in a zip, is listed on; its switch is saved; a broken one is marked and never
    /// loaded; the "Use mods" switch leaves them all out; none of it asks for an apply; one removed is kept beside.
    #[test]
    fn a_cosmetics_file_is_listed_with_its_switch() {
        let data = temp("cosmetics");
        let src = data.join("in");
        std::fs::create_dir_all(&src).unwrap();
        let good = cosmetics_file();
        std::fs::write(src.join("bad.mvsskins"), b"nothing").unwrap();
        std::fs::write(src.join("ring.zip"), zip_of(&[("pack/ring.mvsskins", &good), ("a.txt", b"a")])).unwrap();
        let mut m = Mods::new(&data);
        m.add(&[src.join("bad.mvsskins"), src.join("ring.zip")], Path::new(""));
        m.finish_add();
        m.cosmetics.finish_reading();
        assert!(!m.dirty(), "nothing to build");
        let r = m.cosmetics_rows();
        assert_eq!(r.iter().map(|r| (r.name.as_str(), r.on)).collect::<Vec<_>>(), [("bad", true), ("Ring", true)]);
        assert!(r[0].refused.is_some() && r[1].refused.is_none() && r[1].adds == "1 ring-out");
        let ring = m.dir().join("ring.mvsskins");
        assert_eq!(m.cosmetics_on(), std::slice::from_ref(&ring));
        m.set_use(false);
        assert!(m.cosmetics_on().is_empty());
        m.set_use(true);
        m.toggle_cosmetics("ring.mvsskins");
        assert!(m.cosmetics_on().is_empty());
        let mut m = Mods::new(&data);
        m.cosmetics.finish_reading();
        assert!(m.cosmetics_on().is_empty(), "the switch is saved");
        m.toggle_cosmetics("ring.mvsskins");
        m.remove_cosmetics("../ring.mvsskins");
        assert_eq!(m.cosmetics_on(), std::slice::from_ref(&ring));
        m.remove_cosmetics("ring.mvsskins");
        assert!(m.cosmetics_on().is_empty() && !ring.exists());
        assert_eq!(std::fs::read(data.join("mods-removed/ring.mvsskins")).unwrap(), good);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A zip's .pak and .sig are taken out by their own names, the rest named as left; a damaged zip and a zip
    /// with no .pak are notes; a zip with two paks of one name is refused; a file of another kind is refused.
    #[test]
    fn a_zip_gives_its_paks_only() {
        let data = temp("zip");
        let src = data.join("in");
        std::fs::create_dir_all(&src).unwrap();
        let z = zip_of(&[
            ("Steve/MinecraftSteve.pak", b"pak bytes"),
            ("Steve/MinecraftSteve.sig", b"sig"),
            ("Steve/README.txt", b"read me"),
            ("../evil.pak", b"no"),
        ]);
        std::fs::write(src.join("steve.zip"), &z).unwrap();
        std::fs::write(src.join("bad.zip"), &z[..z.len() / 2]).unwrap();
        std::fs::write(src.join("none.zip"), zip_of(&[("a.txt", b"a")])).unwrap();
        std::fs::write(src.join("twins.zip"), zip_of(&[("a/Twin.pak", b"big"), ("b/twin.PAK", b"small")])).unwrap();
        std::fs::write(src.join("photo.png"), b"png").unwrap();
        let mut m = Mods::new(&data);
        let all = ["steve.zip", "bad.zip", "none.zip", "twins.zip", "photo.png"].map(|f| src.join(f));
        m.add(&all, Path::new(""));
        assert_eq!(m.notes.len(), 1, "a note while it goes on");
        m.finish_add();
        assert_eq!(std::fs::read(m.dir().join("MinecraftSteve.pak")).unwrap(), b"pak bytes");
        assert!(m.dir().join("MinecraftSteve.sig").is_file() && !m.dir().join("README.txt").exists());
        assert!(!data.join("evil.pak").exists() && !m.dir().join("evil.pak").exists());
        assert!(!m.dir().join("Twin.pak").exists() && !m.dir().join("twin.PAK").exists());
        let tones: Vec<Tone> = m.notes.iter().map(|n| n.tone).collect();
        assert_eq!(tones, [Tone::Ok, Tone::Plain, Tone::Bad, Tone::Warn, Tone::Bad, Tone::Warn]);
        assert!(m.notes[1].text.contains("Steve/README.txt") && m.notes[1].text.contains("../evil.pak"));
        assert_eq!(m.notes[4].text, w::zip_twins("twins.zip", "twin.PAK"));
        assert_eq!(m.list.mods.len(), 1);
        // a pak added again replaces the copy
        std::fs::write(src.join("MinecraftSteve.pak"), b"newer").unwrap();
        m.add(&[src.join("MinecraftSteve.pak")], Path::new(""));
        m.finish_add();
        assert_eq!(std::fs::read(m.dir().join("MinecraftSteve.pak")).unwrap(), b"newer");
        assert_eq!(m.notes[0].text, w::mod_replaced("MinecraftSteve"));
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A failed apply shows on the page with its reason until the next apply clears it.
    #[test]
    fn a_failed_apply_is_shown() {
        let data = temp("failed");
        let mut m = Mods::new(&data);
        m.failed = Some("the mod layer is not built yet".into());
        assert_eq!(m.view(true, false).applied, Applied::Failed("the mod layer is not built yet".into()));
        assert_eq!(m.view(true, true).applied, Applied::Applying);
        let _ = std::fs::remove_dir_all(&data);
    }
}
