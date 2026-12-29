//! The library commands the UI can call.
//!
//! All of them are `async` in Tauri's sense: they run off the window thread, so
//! a slow disk or network never freezes the interface.

use crate::artwork::{self, Artwork};
use crate::catalog::{self, Card, Details, PersonHit, Resume};
use crate::metadata::{self, Candidate, Fail, Kind, Tmdb};
use crate::shots::Shots;
use crate::{library, secrets};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

type Result<T> = std::result::Result<T, String>;

const TMDB_KEY: &str = "tmdb";
const ARTWORK_WORKERS: usize = 6;

pub struct Library {
    file: PathBuf,
    /// The library file that could not be read any more and was set aside.
    pub damaged: Option<PathBuf>,
    /// Where downloaded subtitles are kept.
    pub subtitles: PathBuf,
    refreshing: AtomicBool,
    /// Set when a refresh is wanted while one is running.
    again: AtomicBool,
}

impl Library {
    pub fn new(dir: &Path) -> Result<Self> {
        let file = dir.join("library.db");
        // Creates it. A damaged one must not keep Binge from opening for good.
        let damaged = library::open_or_replace(&file)?;
        Ok(Library { damaged, file, subtitles: dir.join("subtitles"), refreshing: Default::default(), again: Default::default() })
    }

    pub fn open(&self) -> Result<Connection> {
        library::open(&self.file)
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Sent to the UI as "library" events while a refresh runs.
#[derive(Clone, Serialize)]
#[serde(tag = "step", rename_all = "kebab-case")]
enum Progress {
    Scanning { folder: String },
    Matching { done: usize, total: usize },
    Finished { problems: Vec<String> },
}

#[derive(Serialize)]
pub struct Source {
    id: i64,
    path: String,
    available: bool,
}

#[tauri::command(async)]
pub fn library_sources(library: State<Library>) -> Result<Vec<Source>> {
    let rows: Vec<(i64, String)> = library
        .open()?
        .prepare("SELECT id, path FROM sources ORDER BY path COLLATE NOCASE")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|(id, path)| Source { id, available: Path::new(&path).is_dir(), path }).collect())
}

#[tauri::command(async)]
pub fn library_add(library: State<Library>, path: String) -> Result<i64> {
    library::add_source(&library.open()?, Path::new(path.trim()))
}

#[tauri::command(async)]
pub fn library_remove(library: State<Library>, id: i64) -> Result<()> {
    library::remove_source(&library.open()?, id)
}

#[tauri::command(async)]
pub fn library_cards(library: State<Library>) -> Result<Vec<Card>> {
    let mut cards = catalog::cards(&library.open()?)?;
    // "@..." marks a picture this app serves itself; anything else is a TMDB path.
    // The end of the address changes with the file behind it, so a new choice shows
    // at once, and a number that is used again does not bring back an old picture.
    let version = |text: &str| text.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
    for card in &mut cards {
        let id = card.id;
        if let Some(custom) = &card.custom_poster {
            card.poster = Some(format!("@custom/{id}/{}", version(custom)));
        } else if card.poster.is_none() {
            card.poster = Some(format!("@beside/{id}/{}", version(&card.path)));
        }
    }
    Ok(cards)
}

#[tauri::command(async)]
pub fn library_people(library: State<Library>, query: String) -> Result<Vec<PersonHit>> {
    catalog::people(&library.open()?, &query)
}

/// Uses a picture from the disk as poster, or goes back to the usual one.
#[tauri::command(async)]
pub fn library_set_poster(library: State<Library>, id: i64, path: Option<String>) -> Result<()> {
    if let Some(path) = &path {
        artwork::read_local(Path::new(path))?;
    }
    library
        .open()?
        .execute("UPDATE titles SET custom_poster = ?1 WHERE id = ?2", rusqlite::params![path, id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command(async)]
pub fn library_resume(library: State<Library>) -> Result<Vec<Resume>> {
    catalog::resume(&library.open()?)
}

#[tauri::command(async)]
pub fn library_details(library: State<Library>, id: i64) -> Result<Details> {
    catalog::details(&library.open()?, id)
}

#[tauri::command(async)]
pub fn library_set_watched(library: State<Library>, paths: Vec<String>, watched: bool) -> Result<()> {
    catalog::set_watched(&library.open()?, &paths, watched, now())
}

#[tauri::command(async)]
pub fn library_start_position(library: State<Library>, path: String) -> Result<f64> {
    catalog::start_position(&library.open()?, &path)
}

/// Scans every folder, then fetches missing metadata. Returns at once. If a
/// refresh is running already, its lookup makes way and the folders are read
/// again, so a folder just added is never overlooked.
#[tauri::command(async)]
pub fn library_refresh(app: AppHandle, library: State<Library>) -> Result<()> {
    if library.refreshing.swap(true, Ordering::SeqCst) {
        library.again.store(true, Ordering::SeqCst);
        return Ok(());
    }
    std::thread::spawn(move || {
        let library = app.state::<Library>();
        loop {
            library.again.store(false, Ordering::SeqCst);
            let mut problems = Vec::new();
            if let Err(e) = library.open().and_then(|conn| refresh(&app, &library, conn, &mut problems)) {
                problems.push(e);
            }
            if library.again.load(Ordering::SeqCst) {
                continue;
            }
            library.refreshing.store(false, Ordering::SeqCst);
            let mut seen = std::collections::HashSet::new();
            problems.retain(|p| seen.insert(p.clone()));
            let _ = app.emit("library", Progress::Finished { problems });
            // Asked for in the very last moment: whoever gets the flag back goes on.
            if !library.again.load(Ordering::SeqCst) || library.refreshing.swap(true, Ordering::SeqCst) {
                return;
            }
        }
    });
    Ok(())
}

fn refresh(app: &AppHandle, library: &Library, mut conn: Connection, problems: &mut Vec<String>) -> Result<()> {
    let sources: Vec<(i64, String)> = conn
        .prepare("SELECT id, path FROM sources")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(|e| e.to_string())?;
    for (id, folder) in sources {
        let _ = app.emit("library", Progress::Scanning { folder });
        match library::scan(&mut conn, id) {
            Ok(report) => problems.extend(report.unreadable.iter().map(|f| format!("{f} could not be read"))),
            Err(e) => problems.push(e),
        }
    }
    // Something changed during the scan. Nothing is looked up before that is settled.
    if library.again.load(Ordering::SeqCst) {
        return Ok(());
    }
    let Some(key) = secrets::read(TMDB_KEY) else { return Ok(()) };
    let step = |done, total| {
        let _ = app.emit("library", Progress::Matching { done, total });
        !library.again.load(Ordering::SeqCst)
    };
    Tmdb::new(&key).and_then(|t| metadata::enrich(&conn, &t, step)).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn tmdb_has_key() -> bool {
    secrets::read(TMDB_KEY).is_some()
}

/// Checks the key with TMDB before saving it, so a typo shows up immediately.
/// An empty key removes the saved one. The key is never sent back to the UI.
#[tauri::command(async)]
pub fn tmdb_set_key(key: String) -> Result<()> {
    let key = key.trim();
    if !key.is_empty() {
        Tmdb::new(key).and_then(|t| t.check()).map_err(|e| e.to_string())?;
    }
    secrets::write(TMDB_KEY, key)
}

fn tmdb() -> Result<Tmdb> {
    let key = secrets::read(TMDB_KEY).ok_or("Add a TMDB key in Settings first")?;
    Tmdb::new(&key).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn match_search(kind: String, query: String, year: Option<u16>) -> Result<Vec<Candidate>> {
    let kind = if kind == "show" { Kind::Show } else { Kind::Movie };
    tmdb()?.search(kind, query.trim(), year).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn match_fix(library: State<Library>, title_id: i64, tmdb_id: i64) -> Result<()> {
    metadata::fix_match(&library.open()?, &tmdb()?, title_id, tmdb_id).map_err(|e: Fail| e.to_string())
}

/// A small pool for artwork, so a wall of posters does not open hundreds of
/// connections at once.
///
/// The latest request comes first: after a quick scroll, what is on the screen
/// now matters more than all that went past.
pub struct ArtworkPool {
    jobs: Arc<(Mutex<Vec<(String, tauri::UriSchemeResponder)>>, Condvar)>,
}

impl ArtworkPool {
    pub fn new(app: AppHandle, artwork: Artwork) -> Self {
        let jobs: Arc<(Mutex<Vec<(String, tauri::UriSchemeResponder)>>, Condvar)> = Default::default();
        let artwork = Arc::new(artwork);
        for _ in 0..ARTWORK_WORKERS {
            let (app, jobs, artwork) = (app.clone(), jobs.clone(), artwork.clone());
            std::thread::spawn(move || loop {
                let (path, responder) = {
                    let mut waiting = jobs.0.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        match waiting.pop() {
                            Some(job) => break job,
                            None => waiting = jobs.1.wait(waiting).unwrap_or_else(|e| e.into_inner()),
                        }
                    }
                };
                responder.respond(answer(picture(&app.state::<Library>(), &artwork, &app.state::<Shots>(), &path)));
            });
        }
        ArtworkPool { jobs }
    }

    pub fn request(&self, path: String, responder: tauri::UriSchemeResponder) {
        self.jobs.0.lock().unwrap_or_else(|e| e.into_inner()).push((path, responder));
        self.jobs.1.notify_one();
    }
}

/// Finds the picture behind an address made by `library_cards`.
fn picture(library: &Library, artwork: &Artwork, shots: &Shots, address: &str) -> Result<(Vec<u8>, &'static str)> {
    let parts: Vec<&str> = address.trim_matches('/').split('/').collect();
    let (source, id) = match parts.as_slice() {
        [source @ ("custom" | "beside"), id, ..] => (*source, id.parse::<i64>().map_err(|_| "not an artwork address")?),
        _ => return artwork.get(address),
    };
    let conn = library.open()?;
    let ask = |sql: &str| -> Result<String> {
        conn.query_row(sql, [id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .map_err(|e| e.to_string())?
            .flatten()
            .ok_or_else(|| "there is no such picture".to_string())
    };
    if source == "custom" {
        if let Ok(picture) = artwork::read_local(Path::new(&ask("SELECT custom_poster FROM titles WHERE id = ?1")?)) {
            return Ok(picture);
        }
        // The chosen file is gone: the usual poster, or else one from the video.
        if let Ok(poster) = ask("SELECT poster FROM titles WHERE id = ?1") {
            return artwork.get(&format!("/w500{poster}"));
        }
    }
    let video = ask("SELECT path FROM files WHERE title_id = ?1 ORDER BY size DESC LIMIT 1")?;
    match artwork::beside(Path::new(&video)) {
        Some(picture) => artwork::read_local(&picture),
        None => shots.get(Path::new(&video)).map(|jpeg| (jpeg, "image/jpeg")),
    }
}

fn answer(picture: Result<(Vec<u8>, &'static str)>) -> tauri::http::Response<Vec<u8>> {
    let response = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
    match picture {
        Ok((bytes, mime)) => response
            .header("Content-Type", mime)
            .header("Cache-Control", "max-age=31536000, immutable")
            .body(bytes),
        Err(e) => response.status(404).header("Content-Type", "text/plain").body(e.into_bytes()),
    }
    .expect("the response headers are fixed and valid")
}
