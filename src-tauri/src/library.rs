//! The library database and the folder scanner.
//!
//! The scanner only ever reads the user's folders. Everything Binge learns or
//! remembers is stored in its own SQLite file.

use crate::naming::{self, Parsed};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const VIDEO: &[&str] = &[
    "mkv", "mp4", "m4v", "mov", "avi", "ts", "m2ts", "mts", "webm", "wmv", "mpg", "mpeg", "flv",
    "ogm", "ogv", "divx", "vob", "rmvb", "3gp", "iso",
];

const SCHEMA: &str = "
CREATE TABLE sources (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    added_at INTEGER NOT NULL,
    scanned_at INTEGER
);
CREATE TABLE collections (
    id INTEGER PRIMARY KEY,            -- TMDB collection id
    name TEXT NOT NULL,
    poster TEXT,
    backdrop TEXT
);
CREATE TABLE titles (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('movie', 'show')),
    name_key TEXT NOT NULL,            -- normalised file name, used for grouping
    title TEXT NOT NULL,
    year INTEGER,
    state TEXT NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending', 'matched', 'unmatched', 'fixed', 'other')),
    tmdb_id INTEGER,
    original_title TEXT,
    overview TEXT,
    tagline TEXT,
    rating REAL,
    runtime INTEGER,
    released TEXT,
    poster TEXT,
    backdrop TEXT,
    logo TEXT,
    custom_poster TEXT,                -- a picture file the user chose
    collection_id INTEGER REFERENCES collections(id),
    added_at INTEGER NOT NULL,
    -- The year in the file names, which groups them. The one online may differ.
    named_year INTEGER
);
CREATE INDEX titles_by_name ON titles (kind, name_key);
CREATE TABLE episodes (
    title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    season INTEGER NOT NULL,
    number INTEGER NOT NULL,
    name TEXT,
    overview TEXT,
    still TEXT,
    aired TEXT,
    runtime INTEGER,
    PRIMARY KEY (title_id, season, number)
);
CREATE TABLE genres (
    title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY (title_id, name)
);
CREATE TABLE people (
    title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    role TEXT,
    photo TEXT,
    PRIMARY KEY (title_id, position)
);
CREATE TABLE files (
    id INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    title_id INTEGER NOT NULL REFERENCES titles(id),
    path TEXT NOT NULL UNIQUE,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    season INTEGER,
    first_episode INTEGER,
    last_episode INTEGER,
    resolution TEXT,
    origin TEXT,
    hdr TEXT,
    added_at INTEGER NOT NULL,
    -- Which rules its name was read with. Older ones are read once more.
    rules INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX files_by_title ON files (title_id, season, first_episode);
-- Subtitles downloaded for a video. They live in Binge's folder.
CREATE TABLE subtitles (
    video TEXT NOT NULL,
    file TEXT NOT NULL,
    language TEXT NOT NULL,
    name TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (video, file)
);
-- Keyed by path, not file id: progress survives removing and re-adding a folder.
CREATE TABLE progress (
    path TEXT PRIMARY KEY,
    position REAL NOT NULL DEFAULT 0,
    duration REAL NOT NULL DEFAULT 0,
    watched INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
";

type Result<T> = std::result::Result<T, String>;

fn db<E: std::fmt::Display>(e: E) -> String {
    format!("library database: {e}")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Next year, because films are often named by a release year slightly ahead.
fn max_year() -> u16 {
    (1970 + now() / 31_556_952 + 1) as u16
}

/// Begins as a writer. One that reads first and writes later fails at once when
/// somebody else has written in between, instead of waiting for its turn.
pub fn begin(conn: &Connection) -> rusqlite::Result<rusqlite::Transaction<'_>> {
    rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)
}

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    prepare(Connection::open(path).map_err(db)?)
}

/// Opens the library, or sets a damaged one aside and starts a new one. Tells
/// where the damaged file is then.
pub fn open_or_replace(path: &Path) -> Result<Option<PathBuf>> {
    let sound = |conn: &Connection| conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)).is_ok_and(|answer| answer == "ok");
    let trouble = match open(path) {
        Ok(conn) if sound(&conn) => return Ok(None),
        Ok(_) => "database disk image is malformed".to_string(),
        Err(e) => e,
    };
    if !path.is_file() || !(trouble.contains("malformed") || trouble.contains("not a database")) {
        return Err(trouble);
    }
    let aside = path.with_file_name(format!("{}.damaged-{}.db", path.file_stem().unwrap_or_default().to_string_lossy(), now()));
    std::fs::rename(path, &aside).map_err(|e| format!("{trouble}; {e}"))?;
    for end in ["-wal", "-shm"] {
        let beside = |p: &Path| PathBuf::from(format!("{}{end}", p.display()));
        let _ = std::fs::rename(beside(path), beside(&aside));
    }
    open(path).map(|_| Some(aside))
}

#[cfg(test)]
pub fn open_in_memory() -> Result<Connection> {
    prepare(Connection::open_in_memory().map_err(db)?)
}

/// The rules for reading names, counted up whenever they change.
const RULES: i64 = 1;

fn prepare(conn: Connection) -> Result<Connection> {
    // Two at once must not both find an empty file, or both bring it up to date.
    static OPENING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
        .map_err(db)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(db)?;
    match version {
        0 => conn.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version = 1; COMMIT;")).map_err(db)?,
        1 => {}
        newer => return Err(format!("this library was made by a newer version of Binge (format {newer})")),
    }
    Ok(conn)
}

pub fn add_source(conn: &Connection, path: &Path) -> Result<i64> {
    if !path.is_dir() {
        return Err(format!("{} is not a folder that can be opened", path.display()));
    }
    add_place(conn, path)
}

/// Like `add_source`, for a place that is not in the file system, such as a server
/// the TV version reads by itself.
pub fn add_place(conn: &Connection, path: &Path) -> Result<i64> {
    let path = tidy(path);
    // The same folder in another spelling is still the same folder.
    let known: Vec<(i64, String)> = conn
        .prepare("SELECT id, path FROM sources")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(db)?;
    if let Some((id, _)) = known.iter().find(|(_, p)| same_path(Path::new(p), &path)) {
        return Ok(*id);
    }
    conn.execute("INSERT INTO sources (path, added_at) VALUES (?1, ?2)", params![path.to_string_lossy(), now()]).map_err(db)?;
    Ok(conn.last_insert_rowid())
}

/// One separator everywhere, none doubled and none at the end.
pub fn tidy(path: &Path) -> PathBuf {
    path.components().collect()
}

/// Forgets a folder. The files themselves are not touched. Videos that another
/// folder of the library reaches as well stay, with all that is known about them.
pub fn remove_source(conn: &Connection, id: i64) -> Result<()> {
    let tx = begin(conn).map_err(db)?;
    let others: Vec<(i64, String)> = tx
        .prepare("SELECT id, path FROM sources WHERE id <> ?1")
        .and_then(|mut q| q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(db)?;
    let files: Vec<(i64, String)> = tx
        .prepare("SELECT id, path FROM files WHERE source_id = ?1")
        .and_then(|mut q| q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(db)?;
    for (file, path) in files {
        if let Some((other, _)) = others.iter().find(|(_, folder)| is_inside(Path::new(&path), Path::new(folder))) {
            tx.execute("UPDATE files SET source_id = ?1 WHERE id = ?2", params![other, file]).map_err(db)?;
        }
    }
    tx.execute("DELETE FROM sources WHERE id = ?1", [id]).map_err(db)?;
    drop_empty_titles(&tx)?;
    tx.commit().map_err(db)
}

fn drop_empty_titles(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM titles WHERE id NOT IN (SELECT title_id FROM files)", []).map_err(db)?;
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    pub found: usize,
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    /// Folders that could not be read. Their videos are kept in the library.
    pub unreadable: Vec<String>,
}

struct Found {
    path: PathBuf,
    /// The path whose name describes the video; differs only for disc folders.
    named: PathBuf,
    size: i64,
    modified: i64,
}

fn walk(root: &Path, unreadable: &mut Vec<PathBuf>) -> Vec<Found> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                unreadable.push(dir);
                continue;
            }
        };
        for entry in entries {
            // A listing that breaks off halfway (a dropped network share) must not
            // make the rest of the folder look deleted.
            let Ok(entry) = entry else {
                unreadable.push(dir.clone());
                break;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            // file_type() does not follow links, so a link loop cannot trap the scan.
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                let lower = name.to_lowercase();
                // ".git" and "$Recycle.Bin", but not "...And Harbour for All" or "$9.99".
                let hidden = lower.strip_prefix('.').is_some_and(|rest| rest.starts_with(char::is_alphanumeric));
                if hidden || lower == "$recycle.bin" || lower.starts_with("$win") || lower.starts_with("$sys") || lower == "system volume information" {
                    continue;
                }
                if name.eq_ignore_ascii_case("BDMV") {
                    match main_disc_title(&path) {
                        Ok(film) => found.extend(film),
                        Err(folder) => unreadable.push(folder),
                    }
                } else {
                    pending.push(path);
                }
            } else if kind.is_file() && is_video(&path) && !naming::is_extra(&path, root) {
                if let Some(file) = describe(path.clone(), path) {
                    found.push(file);
                }
            }
        }
    }
    found
}

/// Two names that differ only in case are two files here.
#[cfg(not(windows))]
pub fn path_key(path: &Path) -> String {
    let parts: Vec<_> = path.components().map(|part| part.as_os_str().to_string_lossy()).filter(|part| part != "/").collect();
    format!("/{}", parts.join("/"))
}

/// Windows paths ignore case, doubled separators and one at the end.
#[cfg(windows)]
pub fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    // Earlier versions noted long paths in the spelling Windows uses for them.
    let text = text.strip_prefix(r"\\?\UNC").map(|rest| format!("\\{rest}")).or(text.strip_prefix(r"\\?\").map(str::to_string)).unwrap_or(text);
    let network = if text.starts_with("\\\\") { "\\\\" } else { "" };
    let parts: Vec<&str> = text.split('\\').filter(|p| !p.is_empty()).collect();
    format!("{network}{}", parts.join("\\")).to_lowercase()
}

fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

pub fn is_inside(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (path_key(path), path_key(folder));
    path == folder || path.strip_prefix(folder.trim_end_matches(std::path::MAIN_SEPARATOR)).is_some_and(|rest| rest.starts_with(std::path::MAIN_SEPARATOR))
}

fn is_video(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| VIDEO.contains(&e.to_ascii_lowercase().as_str()))
}

fn describe(path: PathBuf, named: PathBuf) -> Option<Found> {
    let meta = std::fs::metadata(&path).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    Some(Found { path, named, size: meta.len() as i64, modified })
}

/// A Blu-ray folder holds dozens of clips; the largest one is the film.
/// `Err` with the folder that could not be read.
fn main_disc_title(bdmv: &Path) -> std::result::Result<Option<Found>, PathBuf> {
    let Some(film) = bdmv.parent() else { return Ok(None) };
    let mut named = film.as_os_str().to_owned();
    named.push(".m2ts");
    let stream = bdmv.join("STREAM");
    if !stream.exists() && std::fs::read_dir(bdmv).is_ok() {
        return Ok(None);
    }
    Ok(std::fs::read_dir(&stream)
        .map_err(|_| stream)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_video(p))
        .filter_map(|p| describe(p, PathBuf::from(&named)))
        .max_by_key(|f| f.size))
}

/// Letters and digits only, so "Spider-Man" and "Spider Man" are one title.
fn name_key(title: &str) -> String {
    let key: String = title.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if key.is_empty() { title.to_lowercase() } else { key }
}

/// `folder` is given for clips: their names, such as "1.mp4", mean something only
/// within one folder, while a film is the same film wherever it lies.
fn title_for(conn: &Connection, parsed: &Parsed, other: bool, folder: Option<&Path>) -> Result<i64> {
    let kind = if parsed.episode.is_some() { "show" } else { "movie" };
    let key = key_for(parsed, folder);
    let mut query = conn
        .prepare_cached("SELECT id, named_year FROM titles WHERE kind = ?1 AND name_key = ?2 ORDER BY id")
        .map_err(db)?;
    let same_name: Vec<(i64, Option<u16>)> = query
        .query_map(params![kind, key], |r| Ok((r.get(0)?, r.get(1)?)))
        .and_then(|rows| rows.collect())
        .map_err(db)?;

    if let Some((id, _)) = same_name.iter().find(|(_, year)| *year == parsed.year) {
        return Ok(*id);
    }
    match parsed.year {
        // "Fargo S01E01" was seen first and "Fargo 2014 S02E01" now tells the year.
        Some(year) => {
            if let Some((id, _)) = same_name.iter().find(|(_, year)| year.is_none()) {
                // With the year it may be found online now, where it was not before.
                conn.execute(
                    "UPDATE titles SET named_year = ?1, year = CASE WHEN state IN ('matched', 'fixed') THEN year ELSE ?1 END,
                        state = CASE WHEN state = 'unmatched' THEN 'pending' ELSE state END WHERE id = ?2",
                    params![year, id],
                )
                .map_err(db)?;
                return Ok(*id);
            }
        }
        // Without a year, join the title only when there is no doubt which one.
        None if same_name.len() == 1 => return Ok(same_name[0].0),
        None => {}
    }
    conn.execute(
        "INSERT INTO titles (kind, name_key, title, year, named_year, state, added_at) VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6)",
        params![kind, key, parsed.title, parsed.year, if other { "other" } else { "pending" }, now()],
    )
    .map_err(db)?;
    Ok(conn.last_insert_rowid())
}

fn key_for(parsed: &Parsed, folder: Option<&Path>) -> String {
    let key = name_key(&parsed.title);
    folder.map_or(key.clone(), |folder| format!("{key}|{}", path_key(folder)))
}

/// Applies newer rules to a video that was read with older ones. It changes its
/// title only if the new reading differs, and never one the user has chosen.
fn read_again(conn: &Connection, path: &str, parsed: &Parsed, other: bool, folder: Option<&Path>) -> Result<()> {
    let (title, kind, key, chosen): (i64, String, String, bool) = conn
        .query_row("SELECT t.id, t.kind, t.name_key, t.state = 'fixed' OR t.custom_poster IS NOT NULL FROM files f JOIN titles t ON t.id = f.title_id WHERE f.path = ?1", [path], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(db)?;
    let wanted = if parsed.episode.is_some() { "show" } else { "movie" };
    let same = kind == wanted && key == key_for(parsed, folder);
    if same {
        conn.execute("UPDATE titles SET named_year = coalesce(?1, named_year) WHERE id = ?2", params![parsed.year, title]).map_err(db)?;
    }
    if !chosen || same {
        let id = if same { title } else { title_for(conn, parsed, other, folder)? };
        let e = parsed.episode.as_ref();
        conn.execute(
            "UPDATE files SET title_id = ?2, season = ?3, first_episode = ?4, last_episode = ?5, resolution = ?6, origin = ?7, hdr = ?8 WHERE path = ?1",
            params![path, id, e.map(|e| e.season), e.map(|e| e.first), e.map(|e| e.last), parsed.resolution, parsed.source, parsed.hdr],
        )
        .map_err(db)?;
    }
    conn.execute("UPDATE files SET rules = ?2 WHERE path = ?1", params![path, RULES]).map_err(db)?;
    Ok(())
}

/// Brings the library in line with one folder. Unchanged files are left alone,
/// so repeat scans are quick and keep manual corrections.
pub fn scan(
    conn: &mut Connection,
    source_id: i64,
) -> Result<ScanReport> {
    let root = root_of(conn, source_id)?;
    // An unplugged drive or a sleeping NAS is not an empty folder.
    if std::fs::read_dir(&root).is_err() {
        return Err(format!("{} is not available right now; nothing was changed", root.display()));
    }

    let mut unreadable = Vec::new();
    let found = walk(&root, &mut unreadable);
    // Some drives answer before they are ready, with a folder that has nothing in it.
    if found.is_empty() && unreadable.is_empty() && std::fs::read_dir(&root).is_ok_and(|mut d| d.next().is_none()) {
        not_suddenly_empty(conn, source_id, &root)?;
    }
    bring_in(conn, source_id, &root, found, unreadable)
}

fn root_of(conn: &Connection, source_id: i64) -> Result<PathBuf> {
    let root = conn.query_row("SELECT path FROM sources WHERE id = ?1", [source_id], |r| r.get::<_, String>(0)).optional().map_err(db)?;
    Ok(root.ok_or("that folder is no longer in the library")?.into())
}

fn not_suddenly_empty(conn: &Connection, source_id: i64, root: &Path) -> Result<()> {
    let had: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM files WHERE source_id = ?1)", [source_id], |r| r.get(0)).map_err(db)?;
    if had {
        return Err(format!("{} is empty right now, so nothing was changed. Remove the folder if it stays that way", root.display()));
    }
    Ok(())
}

/// The same for a place whose files were listed elsewhere: (path, size, modified) of
/// everything in it. `unreadable` holds the folders that could not be listed.
pub fn absorb(conn: &mut Connection, source_id: i64, files: Vec<(PathBuf, i64, i64)>, unreadable: Vec<PathBuf>) -> Result<ScanReport> {
    let root = root_of(conn, source_id)?;
    if files.is_empty() && unreadable.is_empty() {
        not_suddenly_empty(conn, source_id, &root)?;
    }
    let mut found = Vec::new();
    // A Blu-ray folder holds dozens of clips; the largest one is the film.
    let mut discs: HashMap<PathBuf, Found> = HashMap::new();
    for (path, size, modified) in files.into_iter().filter(|(path, ..)| is_video(path)) {
        let disc = path.ancestors().find(|dir| dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case("BDMV"))).and_then(Path::parent);
        if let Some(film) = disc {
            let mut named = film.as_os_str().to_owned();
            named.push(".m2ts");
            let clip = Found { named: named.into(), path: path.clone(), size, modified };
            match discs.get(film) {
                Some(best) if best.size >= size => {}
                _ => drop(discs.insert(film.to_path_buf(), clip)),
            }
        } else if !naming::is_extra(&path, &root) {
            found.push(Found { named: path.clone(), path, size, modified });
        }
    }
    found.extend(discs.into_values());
    bring_in(conn, source_id, &root, found, unreadable)
}

fn bring_in(conn: &mut Connection, source_id: i64, root: &Path, found: Vec<Found>, unreadable: Vec<PathBuf>) -> Result<ScanReport> {
    let mut report = ScanReport::default();
    let mut beside: HashMap<PathBuf, usize> = HashMap::new();
    for f in &found {
        *beside.entry(f.named.parent().unwrap_or(root).to_path_buf()).or_default() += 1;
    }
    report.found = found.len();

    // Immediate: a watch position saved meanwhile waits its turn instead of breaking this.
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(db)?;
    let there: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM sources WHERE id = ?1)", [source_id], |r| r.get(0)).map_err(db)?;
    if !there {
        return Ok(ScanReport::default()); // removed while its files were being listed
    }
    let mut known: HashMap<String, (i64, i64, i64)> = {
        let mut query = tx.prepare("SELECT path, size, modified, rules FROM files WHERE source_id = ?1").map_err(db)?;
        let rows = query
            .query_map([source_id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))
            .and_then(|rows| rows.collect())
            .map_err(db)?;
        rows
    };
    let max_year = max_year();
    for file in found {
        let path = file.path.to_string_lossy().into_owned();
        let alone = beside.get(file.named.parent().unwrap_or(root)) == Some(&1);
        let read = || {
            let parsed = naming::parse_beside(&file.named, root, max_year, alone);
            let other = naming::is_other(&file.named, &parsed);
            (parsed, other)
        };
        let folder = |other: bool| file.path.parent().filter(|_| other);
        let old = known.remove(&path);
        if old.is_some_and(|(_, _, rules)| rules < RULES) {
            let (parsed, other) = read();
            read_again(&tx, &path, &parsed, other, folder(other))?;
        }
        match old {
            Some((size, modified, _)) if (size, modified) == (file.size, file.modified) => {}
            Some(_) => {
                tx.execute(
                    "UPDATE files SET size = ?1, modified = ?2 WHERE path = ?3",
                    params![file.size, file.modified, path],
                )
                .map_err(db)?;
                // Another video under the same name: the place where the old one was left
                // means nothing any more. Small changes are only new tags.
                if old.is_some_and(|(size, ..)| (size - file.size).abs() * 50 > size) {
                    tx.execute("UPDATE progress SET position = 0 WHERE path = ?1", [&path]).map_err(db)?;
                }
                report.changed += 1;
            }
            None => {
                let (parsed, other) = read();
                let title = title_for(&tx, &parsed, other, folder(other))?;
                let episode = parsed.episode.as_ref();
                // OR IGNORE: the same file can be reached through two overlapping folders.
                report.added += tx
                    .execute(
                        "INSERT OR IGNORE INTO files (source_id, title_id, path, size, modified, season,
                            first_episode, last_episode, resolution, origin, hdr, added_at, rules)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![
                            source_id, title, path, file.size, file.modified,
                            episode.map(|e| e.season), episode.map(|e| e.first), episode.map(|e| e.last),
                            parsed.resolution, parsed.source, parsed.hdr, now(), RULES
                        ],
                    )
                    .map_err(db)?;
            }
        }
    }
    for path in known.keys() {
        if unreadable.iter().any(|dir| Path::new(path).starts_with(dir)) {
            continue;
        }
        report.removed += tx.execute("DELETE FROM files WHERE path = ?1", [path]).map_err(db)?;
    }
    drop_empty_titles(&tx)?;
    tx.execute("UPDATE sources SET scanned_at = ?1 WHERE id = ?2", params![now(), source_id]).map_err(db)?;
    tx.commit().map_err(db)?;

    report.unreadable = unreadable.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("binge-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
        fn file(&self, path: &str, bytes: usize) -> PathBuf {
            let full = self.0.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, vec![0u8; bytes]).unwrap();
            full
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn memory() -> Connection {
        open_in_memory().unwrap()
    }
    fn titles(conn: &Connection) -> Vec<(String, String, Option<u16>, i64)> {
        conn.prepare(
            "SELECT kind, title, year, (SELECT count(*) FROM files WHERE title_id = titles.id)
             FROM titles ORDER BY kind, title, year",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
    }

    #[test]
    fn groups_files_into_titles() {
        let dir = Folder::new("group");
        dir.file("Heat.1995.1080p.BluRay.mkv", 1);
        dir.file("Heat.1995.2160p.Remux.HDR.mkv", 1);
        dir.file("Fargo/Season 1/Fargo.S01E01.mkv", 1);
        dir.file("Fargo/Season 1/Fargo.S01E02.mkv", 1);
        dir.file("Fargo/Season 1/Fargo.S01E02.srt", 1);
        dir.file("Heat.1995/Sample/heat-sample.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        let report = scan(&mut conn, id).unwrap();
        assert_eq!((report.found, report.added, report.removed), (4, 4, 0));
        assert_eq!(
            titles(&conn),
            [("movie".into(), "Heat".into(), Some(1995), 2), ("show".into(), "Fargo".into(), None, 2)]
        );
    }

    #[test]
    fn a_list_from_a_server_is_read_like_a_folder() {
        let mut conn = memory();
        let id = add_place(&conn, Path::new("/smb/nas/films/")).unwrap();
        assert_eq!(add_place(&conn, Path::new("/smb/nas//films")).unwrap(), id);
        let at = |name: &str, size| (PathBuf::from(format!("/smb/nas/films/{name}")), size, 1);
        let list = || vec![
            at("Heat.1995.1080p.mkv", 9), at("Fargo/Season 1/Fargo.S01E01.mkv", 5), at("Fargo/Season 1/Fargo.S01E01.srt", 1),
            at("Lantern Road (2015)/BDMV/STREAM/00001.m2ts", 3), at("Lantern Road (2015)/BDMV/STREAM/00002.m2ts", 90), at("Heat-sample.mkv", 1),
        ];
        assert_eq!(absorb(&mut conn, id, list(), vec![]).unwrap().added, 3);
        assert_eq!(titles(&conn).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["Heat", "Lantern Road", "Fargo"]);
        // A server that is still waking up, and a folder that cannot be read, take nothing away.
        assert!(absorb(&mut conn, id, vec![], vec![]).is_err());
        assert_eq!(absorb(&mut conn, id, vec![], vec![PathBuf::from("/smb/nas/films")]).unwrap().removed, 0);
        assert_eq!(absorb(&mut conn, id, list().split_off(1), vec![]).unwrap().removed, 1);
    }

    #[test]
    fn a_year_seen_later_joins_the_same_show() {
        let dir = Folder::new("year");
        dir.file("Fargo.S01E01.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        dir.file("Fargo.2014.S02E01.mkv", 1);
        scan(&mut conn, id).unwrap();
        assert_eq!(titles(&conn), [("show".into(), "Fargo".into(), Some(2014), 2)]);
    }

    #[test]
    fn remakes_stay_apart() {
        let dir = Folder::new("remake");
        dir.file("Dune.1984.mkv", 1);
        dir.file("Dune.2021.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        assert_eq!(titles(&conn).len(), 2);
    }

    #[test]
    fn rescans_notice_changes_and_keep_corrections() {
        let dir = Folder::new("rescan");
        let heat = dir.file("Heat.1995.mkv", 1);
        dir.file("Dune.2021.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        conn.execute("UPDATE titles SET title = 'My Heat', state = 'fixed' WHERE title = 'Heat'", []).unwrap();
        conn.execute("INSERT INTO progress VALUES (?1, 60, 100, 0, 0)", [heat.to_string_lossy()]).unwrap();

        assert_eq!(scan(&mut conn, id).unwrap(), ScanReport { found: 2, ..Default::default() });
        assert!(titles(&conn).iter().any(|t| t.1 == "My Heat"));

        dir.file("Dune.2021.mkv", 5);
        fs::remove_file(&heat).unwrap();
        let report = scan(&mut conn, id).unwrap();
        assert_eq!((report.added, report.changed, report.removed), (0, 1, 1));
        assert_eq!(titles(&conn).len(), 1);
        let kept: i64 = conn.query_row("SELECT count(*) FROM progress", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 1, "watch progress was lost with the file");
    }

    #[test]
    fn an_unavailable_folder_changes_nothing() {
        let dir = Folder::new("offline");
        dir.file("Heat.1995.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        fs::remove_dir_all(&dir.0).unwrap();
        assert!(scan(&mut conn, id).is_err());
        assert_eq!(titles(&conn).len(), 1);
    }

    #[test]
    fn disc_folders_count_as_one_film() {
        let dir = Folder::new("disc");
        dir.file("Heat (1995)/BDMV/STREAM/00001.m2ts", 10);
        dir.file("Heat (1995)/BDMV/STREAM/00800.m2ts", 900);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        assert_eq!(titles(&conn), [("movie".into(), "Heat".into(), Some(1995), 1)]);
        let path: String = conn.query_row("SELECT path FROM files", [], |r| r.get(0)).unwrap();
        assert!(path.ends_with("00800.m2ts"));
    }

    #[test]
    fn removing_a_source_leaves_the_files() {
        let dir = Folder::new("remove");
        let heat = dir.file("Heat.1995.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        remove_source(&conn, id).unwrap();
        assert!(titles(&conn).is_empty());
        assert!(heat.is_file());
    }

    #[test]
    #[cfg(windows)]
    fn similar_folder_names_are_not_nested() {
        assert!(is_inside(Path::new("X:/Films/a.mkv"), Path::new("x:\\films\\")));
        assert!(!is_inside(Path::new("X:/Films2/a.mkv"), Path::new("X:/Films")));
    }

    #[test]
    fn clips_of_the_same_name_stay_apart() {
        let dir = Folder::new("samename");
        for name in ["A/1.mp4", "B/1.mp4", "A/Scene 720p.mp4", "A/Scene 1080p.mp4"] {
            dir.file(name, 1);
        }
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        // Two qualities of one scene are one title; everything else is its own.
        let names: Vec<_> = titles(&conn).into_iter().map(|t| (t.0, t.1, t.3)).collect();
        let movie = |name: &str, files| ("movie".to_string(), name.to_string(), files);
        assert_eq!(names, [movie("1", 1), movie("1", 1), movie("Scene", 2)]);
    }

    /// Shows how a real folder is read, without storing anything:
    /// BINGE_SCAN=<folder> cargo test --lib scan_report -- --ignored --nocapture
    #[test]
    #[ignore = "needs a real folder"]
    fn scan_report() {
        let root = PathBuf::from(std::env::var("BINGE_SCAN").expect("set BINGE_SCAN"));
        let mut conn = memory();
        let id = add_source(&conn, &root).unwrap();
        let started = std::time::Instant::now();
        let report = scan(&mut conn, id).unwrap();
        println!("SCAN {} files in {:?}, {} unreadable folders", report.found, started.elapsed(), report.unreadable.len());
        let mut query = conn
            .prepare(
                "SELECT CASE t.state WHEN 'other' THEN 'other' ELSE t.kind END, t.title, t.year, count(*), group_concat(DISTINCT f.season), group_concat(DISTINCT f.resolution),
                    group_concat(DISTINCT f.hdr), min(f.path)
                 FROM titles t JOIN files f ON f.title_id = t.id GROUP BY t.id ORDER BY t.kind, t.title",
            )
            .unwrap();
        let mut rows = query.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let text = |i: usize| r.get::<_, Option<String>>(i).unwrap().unwrap_or_default();
            let year = r.get::<_, Option<i64>>(2).unwrap().map_or("-".to_string(), |y| y.to_string());
            let files: i64 = r.get(3).unwrap();
            let path = PathBuf::from(text(7));
            let shown = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
            println!("ROW {} | {} | {year} | files {files} | seasons {} | {} {} | {shown}", text(0), text(1), text(4), text(5), text(6));
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn paths_keep_their_case() {
        assert!(is_inside(Path::new("/films//a.mkv"), Path::new("/films/")));
        assert!(is_inside(Path::new("/films/a.mkv"), Path::new("/")));
        assert!(!is_inside(Path::new("/films2/a.mkv"), Path::new("/films")));
        assert!(!is_inside(Path::new("/Films/a.mkv"), Path::new("/films")));
        assert!(!is_inside(Path::new("/films\\a.mkv"), Path::new("/films")));
        assert_eq!(tidy(Path::new("/films//new/")), PathBuf::from("/films/new"));
    }

    #[test]
    #[cfg(windows)]
    fn spelling_of_a_path_does_not_matter() {
        // A library folder may be a whole drive, which ends in a separator.
        assert!(is_inside(Path::new("P:\\Clips\\a.mp4"), Path::new("P:\\\\Clips")));
        assert!(is_inside(Path::new("P:\\Clips\\a.mp4"), Path::new("p:/")));
        assert!(!is_inside(Path::new("P:\\Clips2\\a.mp4"), Path::new("P:\\Clips")));
        assert!(is_inside(Path::new("\\\\nas\\films\\a.mkv"), Path::new("\\\\NAS\\films\\")));
        assert!(!is_inside(Path::new("\\\\nas\\films\\a.mkv"), Path::new("nas\\films")));
        assert_eq!(tidy(Path::new("P:\\\\Clips/")), PathBuf::from("P:\\Clips"));
        let dir = Folder::new("spelling");
        let conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        let other = dir.0.to_string_lossy().replace('\\', "/").to_uppercase() + "/";
        assert_eq!(add_source(&conn, Path::new(&other)).unwrap(), id);
    }

    #[test]
    fn a_folder_inside_another_keeps_its_videos() {
        let dir = Folder::new("nested");
        dir.file("Films/Heat.1995.mkv", 1);
        dir.file("Fargo.1996.mkv", 1);
        let mut conn = memory();
        let outer = add_source(&conn, &dir.0).unwrap();
        add_source(&conn, &dir.0.join("Films")).unwrap();
        scan(&mut conn, outer).unwrap();
        conn.execute("UPDATE titles SET state = 'fixed' WHERE title = 'Heat'", []).unwrap();
        remove_source(&conn, outer).unwrap();
        let left: Vec<(String, String)> = conn.prepare("SELECT title, state FROM titles").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(left, [("Heat".to_string(), "fixed".to_string())]);
    }

    #[test]
    fn newer_rules_read_old_names_again() {
        let dir = Folder::new("rules");
        for name in ["Movies 2019/Lantern Road (2018).mkv", "Movies 2019/Harbour.2017.mkv", "Movies 2019/Garden.2016.mkv"] {
            dir.file(name, 1);
        }
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        // As an older version would have left it: one film with three versions, and one the user chose.
        conn.execute_batch(
            "INSERT INTO titles (id, kind, name_key, title, year, state, added_at) VALUES (90, 'movie', 'movies', 'Movies', 2019, 'matched', 0), (91, 'movie', 'x', 'Chosen', 2016, 'fixed', 0);
             UPDATE files SET rules = 0, title_id = CASE WHEN path LIKE '%Garden%' THEN 91 ELSE 90 END; DELETE FROM titles WHERE id < 90;",
        )
        .unwrap();
        scan(&mut conn, id).unwrap();
        let names: Vec<_> = titles(&conn).into_iter().map(|t| (t.1, t.3)).collect();
        assert_eq!(names, [("Chosen".to_string(), 1), ("Harbour".into(), 1), ("Lantern Road".into(), 1)]);
    }

    #[test]
    fn a_damaged_library_is_set_aside() {
        let dir = Folder::new("damaged");
        let file = dir.0.join("library.db");
        assert_eq!(open_or_replace(&file).unwrap(), None);
        assert_eq!(open_or_replace(&file).unwrap(), None);
        fs::write(&file, vec![7u8; 5000]).unwrap();
        let aside = open_or_replace(&file).unwrap().unwrap();
        assert_eq!(fs::read(&aside).unwrap(), vec![7u8; 5000]);
        assert!(titles(&open(&file).unwrap()).is_empty());
        // A newer format is not damage, and is left alone.
        open(&file).unwrap().execute_batch("PRAGMA user_version = 99").unwrap();
        assert!(open_or_replace(&file).unwrap_err().contains("newer version"));
    }

    #[test]
    fn a_drive_that_is_not_ready_is_not_empty() {
        let dir = Folder::new("notready");
        let film = dir.file("Heat.1995.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        scan(&mut conn, id).unwrap();
        fs::remove_file(&film).unwrap();
        assert!(scan(&mut conn, id).unwrap_err().contains("empty right now"));
        assert_eq!(titles(&conn).len(), 1);
    }

    #[test]
    fn a_folder_removed_during_the_check_is_no_error() {
        let dir = Folder::new("gone");
        dir.file("Heat.1995.mkv", 1);
        let mut conn = memory();
        let id = add_source(&conn, &dir.0).unwrap();
        remove_source(&conn, id).unwrap();
        assert!(scan(&mut conn, id).unwrap_err().contains("no longer"));
    }
}
