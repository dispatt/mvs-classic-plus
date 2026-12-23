//! (the fork's own) The launcher's cosmetic files: the `.mvsskins` files of the mods folder and of the folders in it
//! (skins, taunts, ring-outs and announcers, `mvs_store::cosmetics`), and which are off (`<data>/cosmetics.json`).
//! Nothing is built from them: the launcher names the ones on to the store when it starts Classic + ([`Files::on`],
//! `mvs_store::cosmetics::set_listed`), and none for Classic.
//!
//! Every file is the player's, read as untrusted and on a thread of its own (its list can be tens of MB): one that
//! does not read is marked on the page and never loaded.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;

use mvs_store::cosmetics::{Cosmetics, Counts, EXT};

/// The list's file beside the mods folder.
const LIST: &str = "cosmetics.json";

/// A file as last seen: a change of its size or time has it read again.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    /// Its path in the mods folder (`Folder/Name.mvsskins`), its key.
    file: String,
    bytes: u64,
    modified: Option<SystemTime>,
}

/// What reading a file gave: its name and what it adds, or why it cannot be used.
type Facts = Result<(String, Counts), String>;

/// One file as the page lists it.
#[derive(Clone, Debug)]
pub struct File {
    seen: Seen,
    /// None while it is read.
    pub facts: Option<Facts>,
    pub on: bool,
}

impl File {
    pub fn key(&self) -> &str {
        &self.seen.file
    }

    pub fn bytes(&self) -> u64 {
        self.seen.bytes
    }

    /// The name its maker gave it, else its file's.
    pub fn name(&self) -> String {
        match &self.facts {
            Some(Ok((label, _))) if !label.trim().is_empty() => label.trim().to_owned(),
            _ => Path::new(&self.seen.file).file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
}

/// The cosmetic files and their list.
#[derive(Debug)]
pub struct Files {
    dir: PathBuf,
    file: PathBuf,
    /// The files turned off (every other one is on).
    off: Vec<String>,
    pub list: Vec<File>,
    reading: Option<Receiver<(Seen, Facts)>>,
}

/// Whether `p` is named as a cosmetics file.
pub fn is_cosmetics(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// The files of `dir` and of the folders in it, by name.
fn look(dir: &Path) -> Vec<Seen> {
    let mut seen = Vec::new();
    let entries = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    let mut add = |ent: &std::fs::DirEntry, prefix: &str| {
        let (Ok(name), Ok(meta)) = (ent.file_name().into_string(), ent.metadata()) else { return };
        if meta.is_file() && is_cosmetics(&ent.path()) {
            seen.push(Seen { file: format!("{prefix}{name}"), bytes: meta.len(), modified: meta.modified().ok() });
        }
    };
    for ent in entries(dir) {
        add(&ent, "");
        if ent.path().is_dir()
            && let Ok(folder) = ent.file_name().into_string()
        {
            entries(&ent.path()).for_each(|e| add(&e, &format!("{folder}/")));
        }
    }
    seen.sort_by_key(|s| s.file.to_lowercase());
    seen
}

impl Files {
    /// The files of the mods folder of the data folder `data`, the folder looked at.
    pub fn new(data: &Path) -> Files {
        let file = data.join(LIST);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let off = v["off"].as_array().into_iter().flatten().filter_map(|k| k.as_str()).map(str::to_owned).collect();
        let mut f = Files { dir: data.join("mods"), file, off, list: Vec::new(), reading: None };
        f.rescan();
        f
    }

    /// The folder looked at again, and what the reading thread has read taken in.
    pub fn rescan(&mut self) {
        self.take_facts();
        let old = std::mem::take(&mut self.list);
        self.list = look(&self.dir)
            .into_iter()
            .map(|seen| File {
                facts: old.iter().find(|f| f.seen == seen).and_then(|f| f.facts.clone()),
                on: !self.off.contains(&seen.file),
                seen,
            })
            .collect();
        let new: Vec<Seen> = self.list.iter().filter(|f| f.facts.is_none()).map(|f| f.seen.clone()).collect();
        if self.reading.is_some() || new.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            for seen in new {
                let facts = Cosmetics::read(&dir.join(&seen.file)).map(|c| (c.label.clone(), c.counts()));
                if tx.send((seen, facts)).is_err() {
                    break;
                }
            }
        });
        self.reading = Some(rx);
    }

    fn take_facts(&mut self) {
        let Some(rx) = &self.reading else { return };
        loop {
            match rx.try_recv() {
                Ok((seen, facts)) => {
                    if let Some(f) = self.list.iter_mut().find(|f| f.seen == seen) {
                        f.facts = Some(facts);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        self.reading = None;
    }

    /// Waits until every file is read (tests).
    #[cfg(test)]
    pub fn finish_reading(&mut self) {
        while self.list.iter().any(|f| f.facts.is_none()) {
            std::thread::yield_now();
            self.rescan();
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let text = serde_json::json!({ "off": self.off }).to_string();
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.file)
    }

    /// The file `key` turned on or off; the list saved.
    pub fn toggle(&mut self, key: &str) -> std::io::Result<()> {
        let Some(f) = self.list.iter_mut().find(|f| f.seen.file == key) else { return Ok(()) };
        f.on = !f.on;
        self.off.retain(|k| k != key);
        if !f.on {
            self.off.push(key.to_owned());
        }
        self.save()
    }

    /// The path of the file `key`; None: no such file.
    pub fn path(&self, key: &str) -> Option<PathBuf> {
        self.list.iter().any(|f| f.seen.file == key).then(|| self.dir.join(key))
    }

    /// The files on that Classic + loads, in the list's order (the first of two that add one thing gives it).
    pub fn on(&self) -> Vec<PathBuf> {
        let good = |f: &&File| f.on && !matches!(f.facts, Some(Err(_)));
        self.list.iter().filter(good).map(|f| self.dir.join(&f.seen.file)).collect()
    }
}
