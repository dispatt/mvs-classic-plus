//! (the fork's own) The relay's leaderboard: each player's totals over the matches its host cores recorded
//! (`mvs_host::HostEvent::Recorded`), kept in `mvs-relay-stats.json` beside the relay's config, and each recorded
//! match as one line of a monthly log (`matches-YYYY-MM.jsonl`) the totals can be made again from.
//!
//! What counts (the user's rules, 2026-12-16): queue and custom matches alike; no match with a bot in it; only a
//! result the games agreed on (`MatchRecord::checked`), or one a player left early, which is a loss for whoever left.
//! The order: win rate, then wins, then ring-outs, then damage; no smallest number of matches.
//!
//! The files are written by a thread of their own (`Writer`), never by the thread that passes the matches' packets:
//! the totals a few seconds after a change and at the relay's stop, each time to a temporary file put in its place.
//! A write that fails (a full disk) is logged and the relay goes on; the totals stay in memory and the next write
//! tries again.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use indexmap::IndexMap;
use mvs_protocol::profile::MatchRecord;
use mvs_protocol::relay_wire::{BoardAnswer, BoardRow};
use serde::{Deserialize, Serialize};

/// The totals' file, beside the relay's config.
pub const STATS_FILE: &str = "mvs-relay-stats.json";
/// The start and end of a month's log file's name: `matches-2026-12.jsonl`.
const LOG_PREFIX: &str = "matches-";
const LOG_SUFFIX: &str = ".jsonl";
/// The totals are written this long after the first change not yet written (ms).
const SAVE_AFTER_MS: f64 = 5000.0;
/// The totals file's own version.
const STATS_VERSION: u32 = 1;

/// One player's totals.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub name: String,
    pub wins: u64,
    pub losses: u64,
    pub draws: u64,
    pub ringouts: u64,
    pub damage: u64,
    /// The end of their last counted match, ms since 1970.
    pub last: u64,
    /// The counted matches by the fighter played (a file from before has none).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub fighters: IndexMap<String, u64>,
}

impl Totals {
    fn games(&self) -> u64 {
        self.wins + self.losses + self.draws
    }

    /// The fighter of the most counted matches (a tie: the one played first), '' none known.
    pub fn main_fighter(&self) -> &str {
        let most = self.fighters.values().copied().max().unwrap_or(0);
        self.fighters.iter().find(|&(_, &n)| n == most && n > 0).map_or("", |(k, _)| k.as_str())
    }
}

/// The totals file.
#[derive(Debug, Default, Serialize, Deserialize)]
struct StatsFile {
    v: u32,
    players: IndexMap<String, Totals>,
}

/// One line of a month's log: a recorded match and who left it.
#[derive(Debug, Serialize, Deserialize)]
pub struct LogLine {
    pub record: MatchRecord,
    pub left: Vec<String>,
}

/// The board's settings (the relay's config: `leaderboard`, `matchLogDays`).
#[derive(Clone, Debug, PartialEq)]
pub struct BoardOptions {
    /// The folder of the totals and the logs (the config's).
    pub dir: PathBuf,
    /// A month's log is deleted once its month ended this many days ago; 0 keeps no log.
    pub log_days: u32,
}

/// Why a recorded match was not counted (the relay's log line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCounted {
    Bot,
    FewPlayers,
    NotAgreed,
}

impl NotCounted {
    pub fn text(self) -> &'static str {
        match self {
            NotCounted::Bot => "a bot played",
            NotCounted::FewPlayers => "fewer than two players",
            NotCounted::NotAgreed => "the games did not agree on the result",
        }
    }
}

/// The players' totals, in memory. `Board` adds the files.
#[derive(Debug, Default)]
pub struct Table {
    rows: IndexMap<String, Totals>,
    /// The ids in board order, made again after a change (None: not made).
    order: Option<Vec<String>>,
}

/// The board order of two players: win rate, wins, ring-outs, damage, all highest first; then name and id, so the
/// order is the same each time.
pub fn board_order(a: (&str, &Totals), b: (&str, &Totals)) -> Ordering {
    let (ta, tb) = (a.1, b.1);
    // wins / games compared without division: wa * gb against wb * ga (a player with no match: 0 over 1)
    let rate = |t: &Totals| if t.games() == 0 { (0, 1) } else { (t.wins, t.games()) };
    let ((na, da), (nb, db)) = (rate(ta), rate(tb));
    let (ra, rb) = (u128::from(na) * u128::from(db), u128::from(nb) * u128::from(da));
    rb.cmp(&ra)
        .then(tb.wins.cmp(&ta.wins))
        .then(tb.ringouts.cmp(&ta.ringouts))
        .then(tb.damage.cmp(&ta.damage))
        .then_with(|| ta.name.to_lowercase().cmp(&tb.name.to_lowercase()))
        .then_with(|| a.0.cmp(b.0))
}

impl Table {
    pub fn from_rows(rows: IndexMap<String, Totals>) -> Table {
        Table { rows, order: None }
    }

    pub fn rows(&self) -> &IndexMap<String, Totals> {
        &self.rows
    }

    /// The match `record` added to its players' totals, `left` the ids of the humans who left it early; Err: why
    /// it does not count (nothing changed).
    pub fn add(&mut self, record: &MatchRecord, left: &[String]) -> Result<(), NotCounted> {
        if record.players.iter().any(|p| p.bot) {
            return Err(NotCounted::Bot);
        }
        let humans: Vec<_> = record.players.iter().filter(|p| !p.id.is_empty()).collect();
        if humans.len() < 2 {
            return Err(NotCounted::FewPlayers);
        }
        if !record.checked && left.is_empty() {
            return Err(NotCounted::NotAgreed);
        }
        // (with no winner agreed and someone gone: the teams no one left win, the others' players lose)
        let left_teams: Vec<i32> = humans.iter().filter(|p| left.contains(&p.id)).map(|p| p.team).collect();
        for p in humans {
            let t = self.rows.entry(p.id.clone()).or_default();
            t.name.clone_from(&p.name);
            t.ringouts += u64::from(p.ringouts);
            t.damage += u64::from(p.damage);
            t.last = t.last.max(record.ended_at);
            if !p.character.is_empty() {
                *t.fighters.entry(p.character.clone()).or_default() += 1;
            }
            if left.contains(&p.id) {
                t.losses += 1;
            } else if record.winning_team >= 0 {
                if p.winner {
                    t.wins += 1;
                } else {
                    t.losses += 1;
                }
            } else if left_teams.is_empty() {
                t.draws += 1;
            } else if left_teams.contains(&p.team) {
                t.losses += 1;
            } else {
                t.wins += 1;
            }
        }
        self.order = None;
        Ok(())
    }

    /// A player taken off the board; false: none of that id.
    pub fn remove(&mut self, id: &str) -> bool {
        self.order = None;
        self.rows.shift_remove(id).is_some()
    }

    fn order(&mut self) -> &[String] {
        if self.order.is_none() {
            let mut ids: Vec<(&String, &Totals)> = self.rows.iter().collect();
            ids.sort_by(|a, b| board_order((a.0, a.1), (b.0, b.1)));
            self.order = Some(ids.into_iter().map(|(id, _)| id.clone()).collect());
        }
        self.order.as_deref().unwrap_or_default()
    }

    /// The answer to a 'leaderboard': the first `limit` rows and `me`'s own.
    pub fn answer(&mut self, me: &str, limit: usize) -> BoardAnswer {
        let order: Vec<String> = self.order().to_vec();
        let row = |place: usize, id: &str, t: &Totals| BoardRow {
            place: u32::try_from(place + 1).unwrap_or(u32::MAX),
            id: id.to_owned(),
            name: t.name.clone(),
            wins: t.wins,
            losses: t.losses,
            draws: t.draws,
            ringouts: t.ringouts,
            damage: t.damage,
            fighter: t.main_fighter().to_owned(),
        };
        let rows = order.iter().take(limit).enumerate().map(|(i, id)| row(i, id, &self.rows[id])).collect();
        let mine = order.iter().position(|id| id == me).map(|i| row(i, me, &self.rows[me]));
        BoardAnswer { rows, me: mine, players: self.rows.len() as u64 }
    }
}

/// What the writer thread is asked.
enum Write {
    /// The totals file's text.
    Totals(String),
    /// A line for the log of the month of `ended_at` (ms since 1970); the logs older than `keep_days` deleted.
    Log { ended_at: u64, line: String, keep_days: u32 },
}

/// The thread that writes the files; its faults come back as log lines.
struct Writer {
    to: Option<Sender<Write>>,
    faults: Receiver<String>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    fn start(dir: PathBuf) -> std::io::Result<Writer> {
        let (to, rx) = channel::<Write>();
        let (fault_to, faults) = channel::<String>();
        let thread = std::thread::Builder::new().name("relay-board".into()).spawn(move || {
            for w in rx {
                let r = match w {
                    Write::Totals(text) => write_swapped(&dir.join(STATS_FILE), text.as_bytes()),
                    Write::Log { ended_at, line, keep_days } => append_log(&dir, ended_at, &line, keep_days),
                };
                if let Err(e) = r {
                    let _ = fault_to.send(e);
                }
            }
        })?;
        Ok(Writer { to: Some(to), faults, thread: Some(thread) })
    }

    fn send(&self, w: Write) {
        if let Some(to) = &self.to {
            let _ = to.send(w);
        }
    }

    /// Everything asked written, the thread ended.
    fn finish(&mut self) {
        self.to = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// `bytes` written to a file beside `file`, then put in its place.
fn write_swapped(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)
        .and_then(|()| std::fs::rename(&tmp, file))
        .map_err(|e| format!("leaderboard: {} not written: {e}", file.display()))
}

/// A month's number (year * 12 + month - 1) and its file name, of `ms` since 1970 (UTC).
fn month_of(ms: u64) -> (i64, String) {
    let days = i64::try_from(ms / 86_400_000).unwrap_or(0);
    // the civil date of a day number (Howard Hinnant's days_from_civil, inverted)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y * 12 + m - 1, format!("{LOG_PREFIX}{y:04}-{m:02}{LOG_SUFFIX}"))
}

/// The month number of a log file's name (None: not a log's).
fn month_of_name(name: &str) -> Option<i64> {
    let ym = name.strip_prefix(LOG_PREFIX)?.strip_suffix(LOG_SUFFIX)?;
    let (y, m) = ym.split_once('-')?;
    let (y, m): (i64, i64) = (y.parse().ok()?, m.parse().ok()?);
    (1..=12).contains(&m).then_some(y * 12 + m - 1)
}

/// `line` added to its month's log; the logs whose month ended more than `keep_days` before it deleted.
fn append_log(dir: &Path, ended_at: u64, line: &str, keep_days: u32) -> Result<(), String> {
    use std::io::Write as _;
    let (month, name) = month_of(ended_at);
    let file = dir.join(&name);
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut f| writeln!(f, "{line}"))
        .map_err(|e| format!("leaderboard: {} not written: {e}", file.display()))?;
    // (a month ended about keep_days / 30 months ago: kept whole until then)
    let keep_months = u64::from(keep_days).div_ceil(30) as i64;
    if let Ok(list) = std::fs::read_dir(dir) {
        for e in list.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if month_of_name(&n).is_some_and(|m| m + keep_months < month) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

/// The totals file read: its rows; an empty board with none. A file that does not read is moved aside
/// (`mvs-relay-stats.json.bad`) and the board starts empty: the error says so.
pub fn read_totals(dir: &Path) -> (IndexMap<String, Totals>, Option<String>) {
    let file = dir.join(STATS_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else { return (IndexMap::new(), None) };
    match serde_json::from_str::<StatsFile>(&text) {
        Ok(s) => (s.players, None),
        Err(e) => {
            let aside = file.with_extension("json.bad");
            let moved = std::fs::rename(&file, &aside).map_or_else(|m| format!(", not moved: {m}"), |()| String::new());
            (
                IndexMap::new(),
                Some(format!(
                    "leaderboard: {} does not read ({e}): {} kept aside{moved}; the board starts empty",
                    file.display(),
                    aside.display()
                )),
            )
        }
    }
}

/// The totals as the file holds them.
fn totals_text(rows: &IndexMap<String, Totals>) -> String {
    let f = StatsFile { v: STATS_VERSION, players: rows.clone() };
    serde_json::to_string(&f).unwrap_or_default()
}

/// The totals made again from the logs of `dir`, oldest month first (the owner's `--board-rebuild`): the matches
/// read and counted. A line that does not read is skipped.
pub fn rebuild(dir: &Path) -> std::io::Result<(Table, usize, usize)> {
    let mut logs: Vec<(i64, PathBuf)> = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| month_of_name(&e.file_name().to_string_lossy()).map(|m| (m, e.path())))
        .collect();
    logs.sort();
    let mut t = Table::default();
    let (mut read, mut counted) = (0, 0);
    for (_, f) in logs {
        for line in std::fs::read_to_string(f)?.lines() {
            let Ok(l) = serde_json::from_str::<LogLine>(line) else { continue };
            read += 1;
            if t.add(&l.record, &l.left).is_ok() {
                counted += 1;
            }
        }
    }
    Ok((t, read, counted))
}

/// The totals written now, whole (the owner's commands, the relay stopped).
pub fn write_totals(dir: &Path, rows: &IndexMap<String, Totals>) -> Result<(), String> {
    write_swapped(&dir.join(STATS_FILE), totals_text(rows).as_bytes())
}

/// The relay's leaderboard: the table, its files, the writer.
pub struct Board {
    table: Table,
    options: BoardOptions,
    writer: Writer,
    /// When the first change not yet written came (ms, the core's clock).
    changed_at: Option<f64>,
}

impl std::fmt::Debug for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Board").field("players", &self.table.rows.len()).field("options", &self.options).finish()
    }
}

impl Board {
    /// The board of `o.dir`, its totals read; the log lines it has to say.
    pub fn open(o: BoardOptions) -> std::io::Result<(Board, Vec<String>)> {
        let (rows, fault) = read_totals(&o.dir);
        let mut said: Vec<String> = fault.into_iter().collect();
        said.push(format!("leaderboard: {} players, {}", rows.len(), o.dir.join(STATS_FILE).display()));
        let writer = Writer::start(o.dir.clone())?;
        Ok((Board { table: Table::from_rows(rows), options: o, writer, changed_at: None }, said))
    }

    /// A recorded match: logged, then counted (Err: why not).
    pub fn recorded(&mut self, record: &MatchRecord, left: &[String], now: f64) -> Result<(), NotCounted> {
        if self.options.log_days > 0 {
            let line = LogLine { record: record.clone(), left: left.to_vec() };
            if let Ok(line) = serde_json::to_string(&line) {
                self.writer.send(Write::Log { ended_at: record.ended_at, line, keep_days: self.options.log_days });
            }
        }
        self.table.add(record, left)?;
        self.changed_at.get_or_insert(now);
        Ok(())
    }

    pub fn answer(&mut self, me: &str, limit: usize) -> BoardAnswer {
        self.table.answer(me, limit)
    }

    /// The timer's turn: the totals handed to the writer once a change is `SAVE_AFTER_MS` old; the writer's faults
    /// since the last turn, for the log.
    pub fn tick(&mut self, now: f64) -> Vec<String> {
        if self.changed_at.is_some_and(|at| now - at >= SAVE_AFTER_MS) {
            self.changed_at = None;
            self.writer.send(Write::Totals(totals_text(&self.table.rows)));
        }
        self.writer.faults.try_iter().collect()
    }

    /// The relay stops: the totals written now, the writer finished; its faults.
    pub fn finish(&mut self) -> Vec<String> {
        if self.changed_at.take().is_some() {
            self.writer.send(Write::Totals(totals_text(&self.table.rows)));
        }
        self.writer.finish();
        self.writer.faults.try_iter().collect()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mvs_protocol::profile::MatchRecordPlayer;

    fn p(id: &str, team: i32, winner: bool, ringouts: u32) -> MatchRecordPlayer {
        MatchRecordPlayer {
            id: id.into(),
            name: id.to_uppercase(),
            team,
            slot: team,
            winner,
            ringouts,
            damage: 100,
            ..MatchRecordPlayer::default()
        }
    }

    fn rec(players: Vec<MatchRecordPlayer>, winning_team: i32, checked: bool) -> MatchRecord {
        MatchRecord { winning_team, checked, players, ended_at: 1_765_000_000_000, ..MatchRecord::default() }
    }

    #[test]
    fn an_agreed_match_counts_and_others_do_not() {
        let mut t = Table::default();
        assert_eq!(t.add(&rec(vec![p("a", 0, true, 3), p("b", 1, false, 1)], 0, true), &[]), Ok(()));
        let (a, b) = (&t.rows()["a"], &t.rows()["b"]);
        assert_eq!((a.wins, a.losses, a.ringouts, a.damage), (1, 0, 3, 100));
        assert_eq!((b.wins, b.losses, b.ringouts), (0, 1, 1));
        // not agreed, a bot, one human: nothing changes
        assert_eq!(
            t.add(&rec(vec![p("a", 0, true, 3), p("b", 1, false, 1)], 0, false), &[]),
            Err(NotCounted::NotAgreed)
        );
        let mut bot = p("", 1, false, 0);
        bot.bot = true;
        assert_eq!(t.add(&rec(vec![p("a", 0, true, 3), bot], 0, true), &[]), Err(NotCounted::Bot));
        assert_eq!(
            t.add(&rec(vec![p("a", 0, true, 3), p("", 1, false, 0)], 0, true), &[]),
            Err(NotCounted::FewPlayers)
        );
        assert_eq!(t.rows()["a"].wins, 1);
        // a custom match counts like any other
        let mut c = rec(vec![p("a", 0, false, 0), p("b", 1, true, 0)], 1, true);
        c.custom = true;
        assert_eq!(t.add(&c, &[]), Ok(()));
        assert_eq!(t.rows()["b"].wins, 1);
    }

    #[test]
    fn the_row_names_the_fighter_played_most() {
        let mut t = Table::default();
        let with = |id: &str, team, won, who: &str| MatchRecordPlayer { character: who.into(), ..p(id, team, won, 0) };
        for who in ["c_shaggy", "c_jason", "c_jason"] {
            assert_eq!(t.add(&rec(vec![with("a", 0, true, who), with("b", 1, false, "")], 0, true), &[]), Ok(()));
        }
        assert_eq!(t.rows()["a"].main_fighter(), "c_jason");
        assert_eq!(t.rows()["b"].main_fighter(), "");
        let a = t.answer("a", 10);
        assert_eq!(a.me.map(|m| m.fighter), Some("c_jason".to_owned()));
        // (a tie goes to the one played first; an old file without the counts reads)
        let mut tie = Totals::default();
        tie.fighters.insert("c_finn".into(), 2);
        tie.fighters.insert("c_jake".into(), 2);
        assert_eq!(tie.main_fighter(), "c_finn");
        let old: Totals =
            serde_json::from_str(r#"{"name":"A","wins":1,"losses":0,"draws":0,"ringouts":0,"damage":0,"last":0}"#)
                .unwrap();
        assert_eq!(old.main_fighter(), "");
    }

    #[test]
    fn leaving_early_is_a_loss_even_unagreed() {
        let mut t = Table::default();
        // b left; only a's report came: no winner agreed
        assert_eq!(t.add(&rec(vec![p("a", 0, false, 0), p("b", 1, false, 0)], -1, false), &["b".into()]), Ok(()));
        assert_eq!((t.rows()["a"].wins, t.rows()["b"].losses), (1, 1));
        // a draw agreed with no one gone
        t.add(&rec(vec![p("a", 0, false, 0), p("b", 1, false, 0)], -1, true), &[]).unwrap();
        assert_eq!((t.rows()["a"].draws, t.rows()["b"].draws), (1, 1));
    }

    #[test]
    fn the_order_is_rate_then_wins_then_ringouts_then_damage() {
        let row = |w, l, r, d| Totals { wins: w, losses: l, ringouts: r, damage: d, ..Totals::default() };
        let mut rows = IndexMap::new();
        rows.insert("ninety".into(), row(90, 10, 0, 0));
        rows.insert("one".into(), row(1, 0, 0, 0));
        rows.insert("two".into(), row(2, 0, 0, 0));
        rows.insert("two_more_ko".into(), row(2, 0, 5, 0));
        rows.insert("none".into(), row(0, 3, 9, 9));
        let mut t = Table::from_rows(rows);
        let a = t.answer("ninety", 10);
        let ids: Vec<&str> = a.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["two_more_ko", "two", "one", "ninety", "none"]);
        assert_eq!(a.me.map(|m| m.place), Some(4));
        assert_eq!(a.players, 5);
        assert_eq!(t.answer("x", 2).rows.len(), 2);
        assert!(t.answer("x", 2).me.is_none());
    }

    #[test]
    fn months_and_their_files() {
        // 2025-12-06 05:46:40 UTC
        let (m, name) = month_of(1_765_000_000_000);
        assert_eq!(name, "matches-2025-12.jsonl");
        assert_eq!(month_of_name(&name), Some(m));
        assert_eq!(m, 2025 * 12 + 11);
        assert_eq!(month_of(0).1, "matches-1970-01.jsonl");
        assert_eq!(month_of_name("matches-2026-13.jsonl"), None);
        assert_eq!(month_of_name("mvs-relay-stats.json"), None);
    }

    #[test]
    fn the_files_read_back_and_a_bad_one_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("mvs-board-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let (mut b, _) = Board::open(BoardOptions { dir: dir.clone(), log_days: 365 }).unwrap();
            b.recorded(&rec(vec![p("a", 0, true, 2), p("b", 1, false, 0)], 0, true), &[], 0.0).unwrap();
            assert!(b.finish().is_empty());
        }
        let (rows, fault) = read_totals(&dir);
        assert!(fault.is_none());
        assert_eq!(rows["a"].wins, 1);
        // the log makes the same totals again
        let (t, read, counted) = rebuild(&dir).unwrap();
        assert_eq!((read, counted), (1, 1));
        assert_eq!(t.rows()["a"], rows["a"]);
        // a damaged file: aside, an empty board
        std::fs::write(dir.join(STATS_FILE), b"{ not json").unwrap();
        let (rows, fault) = read_totals(&dir);
        assert!(rows.is_empty() && fault.is_some());
        assert!(dir.join("mvs-relay-stats.json.bad").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
