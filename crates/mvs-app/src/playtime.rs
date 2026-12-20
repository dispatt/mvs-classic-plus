//! (the fork's own) The player's time in the game: `playtime.json` of the data folder (`{"seconds": n}`), the
//! seconds of every run of the player's game (`--play`) added up, menus and matches alike. Kept in a file of its
//! own, not in the stats file, whose format a change would make an older game read as a newer one. The profile's
//! career stats show it (mvs-ui `ProfileValues::played_seconds`).
//!
//! `start` reads the file once and starts the clock; a thread writes the total every SAVE_EVERY, and `stop` writes it
//! at the game's end. A crash loses at most SAVE_EVERY. A file there that does not read is left as it is (logged):
//! the run counts from 0 and writes nothing.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const FILE: &str = "playtime.json";
/// The total is written this often while the game runs.
const SAVE_EVERY: Duration = Duration::from_secs(60);

struct Clock {
    file: PathBuf,
    /// The seconds of the earlier runs, as the file had them at the start.
    before: u64,
    started: Instant,
    stopped: bool,
    /// False: the file there did not read, and is not written over.
    writes: bool,
}

static CLOCK: OnceLock<Mutex<Clock>> = OnceLock::new();

fn lock(m: &Mutex<Clock>) -> std::sync::MutexGuard<'_, Clock> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The seconds a `playtime.json`'s text holds (None for anything else).
fn read_seconds(text: &str) -> Option<u64> {
    serde_json::from_str::<Value>(text).ok().and_then(|v| v.get("seconds").and_then(Value::as_u64))
}

/// The seconds the data folder `data`'s play time file holds (None: none saved, or not readable): the launcher's
/// About reads it.
pub fn saved(data: &Path) -> Option<u64> {
    std::fs::read_to_string(data.join(FILE)).ok().and_then(|t| read_seconds(&t))
}

/// The clock started on the data folder `data` (the player's game only; once a process).
pub fn start(data: &Path) {
    let file = data.join(FILE);
    let (before, writes) = match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (0, true),
        Err(e) => {
            eprintln!("mvs: playtime: {} not read: {e}; left as it is", file.display());
            (0, false)
        }
        Ok(t) => match read_seconds(&t) {
            Some(n) => (n, true),
            None => {
                eprintln!("mvs: playtime: {} is not a play time; left as it is", file.display());
                (0, false)
            }
        },
    };
    let clock = Clock { file, before, started: Instant::now(), stopped: false, writes };
    if CLOCK.set(Mutex::new(clock)).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name("mvs playtime".into()).spawn(|| {
        loop {
            std::thread::sleep(SAVE_EVERY);
            let Some(c) = CLOCK.get() else { return };
            if lock(c).stopped {
                return;
            }
            save();
        }
    });
    if let Err(e) = spawned {
        eprintln!("mvs: playtime: the saver did not start: {e}; the time is saved at the end only");
    }
}

/// The seconds played, every run's with this one's so far, and this run's; None when the clock is not started (a
/// test or dev run).
pub fn seconds() -> Option<(u64, u64)> {
    let c = lock(CLOCK.get()?);
    let now = c.started.elapsed().as_secs();
    Some((c.before + now, now))
}

/// The total written to the file (logged when it cannot be).
fn save() {
    let Some(c) = CLOCK.get() else { return };
    let (file, total) = {
        let c = lock(c);
        if !c.writes {
            return;
        }
        (c.file.clone(), c.before + c.started.elapsed().as_secs())
    };
    let text = json!({ "seconds": total }).to_string();
    let part = file.with_extension("json.part");
    let r = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &file));
    if let Err(e) = r {
        eprintln!("mvs: playtime: {} not written: {e}", file.display());
    }
}

/// The game's end: the total written, and the saver stopped.
pub fn stop() {
    let Some(c) = CLOCK.get() else { return };
    if std::mem::replace(&mut lock(c).stopped, true) {
        return;
    }
    save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_its_seconds_or_none() {
        assert_eq!(read_seconds(r#"{"seconds": 3600}"#), Some(3600));
        assert_eq!(read_seconds("{}"), None);
        assert_eq!(read_seconds("not json"), None);
        assert_eq!(read_seconds(r#"{"seconds": -4}"#), None);
    }
}
