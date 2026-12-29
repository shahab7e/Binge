//! What the UI can ask for. It names a hit by number only: addresses and keys
//! stay here.

use super::opensubtitles::{fingerprint, OpenSubtitles};
use super::subdl::SubDl;
use super::{forget, keep, kept, language_in, package, rank, readable, remember, Found, Hit, Origin, Result, Wanted, LANGUAGES, LARGEST};
use crate::api::{now, Library};
use crate::mpv::Mpv;
use crate::subtitles::Settings;
use crate::{secrets, Player};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

const SUBDL: &str = "subdl";
const OPEN: &str = "opensubtitles";
/// Kinds of subtitle files that can be added from the disk.
const FILES: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi"];

/// The last search. A new one makes the numbers of the old one invalid.
#[derive(Default)]
pub struct Online(Mutex<Shown>);

#[derive(Default)]
struct Shown {
    turn: u64,
    video: String,
    wanted: Wanted,
    found: Vec<Found>,
}

/// Test runs, which have a data folder of their own, may bring a server of their
/// own as well. With the user's real keys this is never possible.
fn test_server() -> Option<String> {
    let set = |name| std::env::var_os(name).is_some();
    (set("BINGE_DATA") && !set("BINGE_REAL_KEYS")).then(|| std::env::var("BINGE_SUBS_SERVER").ok()).flatten()
}

fn subdl(key: &str) -> Result<SubDl> {
    match test_server() {
        Some(base) => SubDl::at(&format!("{base}/subdl"), &base, key),
        None => SubDl::new(key),
    }
}

fn opensubtitles(key: &str) -> Result<OpenSubtitles> {
    match test_server() {
        Some(base) => OpenSubtitles::at(&format!("{base}/open"), key),
        None => OpenSubtitles::new(key),
    }
}

#[derive(Serialize)]
pub struct Setup {
    subdl: bool,
    opensubtitles: bool,
    languages: Vec<String>,
    known: Vec<(&'static str, &'static str)>,
}

#[tauri::command(async)]
pub fn subs_setup(settings: State<Settings>) -> Setup {
    let has = |name| secrets::read(name).is_some();
    Setup { subdl: has(SUBDL), opensubtitles: has(OPEN), languages: settings.languages(), known: LANGUAGES.iter().map(|(code, name, _)| (*code, *name)).collect() }
}

/// Checks the key with its service before saving it. An empty one removes it.
#[tauri::command(async)]
pub fn subs_set_key(service: String, key: String) -> Result<()> {
    let key = key.trim();
    let name = match service.as_str() {
        SUBDL => SUBDL,
        OPEN => OPEN,
        _ => return Err("there is no such service".into()),
    };
    if !key.is_empty() {
        if name == SUBDL { subdl(key)?.check()? } else { opensubtitles(key)?.check()? }
    }
    secrets::write(name, key)
}

#[tauri::command(async)]
pub fn subs_set_languages(settings: State<Settings>, languages: Vec<String>) -> Result<Vec<String>> {
    settings.set_languages(languages)
}

/// What the library knows about a video, or else what its name says.
fn describe(library: &Library, path: &str) -> Result<Wanted> {
    let file_name = Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let known = library
        .open()?
        .query_row(
            "SELECT t.title, t.year, CASE WHEN t.state IN ('matched', 'fixed') THEN t.tmdb_id END, f.season, f.first_episode, t.state
             FROM files f JOIN titles t ON t.id = f.title_id WHERE f.path = ?1",
            [path],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| format!("library database: {e}"))?;
    Ok(match known {
        Some((text, year, tmdb_id, season, episode)) => Wanted { text, year, tmdb_id, season, episode, file_name, ..Default::default() },
        None => {
            let parsed = crate::naming::parse(Path::new(path), Path::new(path).parent().unwrap_or(Path::new("")), super::next_year());
            let episode = parsed.episode.as_ref();
            Wanted { text: parsed.title.clone(), year: parsed.year, season: episode.map(|e| e.season.into()), episode: episode.map(|e| e.first.into()), file_name, ..Default::default() }
        }
    })
}

#[derive(Serialize)]
pub struct Query {
    text: String,
    year: Option<u16>,
    season: Option<i64>,
    episode: Option<i64>,
}

#[tauri::command(async)]
pub fn subs_query(library: State<Library>, path: String) -> Result<Query> {
    let w = describe(&library, &path)?;
    Ok(Query { text: w.text, year: w.year, season: w.season, episode: w.episode })
}

#[derive(Serialize)]
struct Numbered {
    id: String,
    #[serde(flatten)]
    hit: Hit,
}

#[derive(Serialize)]
pub struct Results {
    hits: Vec<Numbered>,
    problems: Vec<String>,
}

/// Asks every service there is a key for, at the same time. `text` replaces the
/// title when the user typed something else.
#[tauri::command(async)]
pub fn subs_search(library: State<Library>, settings: State<Settings>, online: State<Online>, path: String, text: String) -> Result<Results> {
    let turn = {
        let mut shown = online.0.lock().unwrap_or_else(|e| e.into_inner());
        shown.turn += 1;
        shown.found.clear();
        shown.turn
    };
    let mut wanted = describe(&library, &path)?;
    wanted.languages = settings.languages();
    if text.trim() != wanted.text.trim() {
        (wanted.text, wanted.tmdb_id, wanted.year) = (text.trim().chars().take(200).collect(), None, None);
    }
    let (first, second) = (secrets::read(SUBDL), secrets::read(OPEN));
    if first.is_none() && second.is_none() {
        return Err("Add a key for SubDL or OpenSubtitles first".into());
    }
    let answers = std::thread::scope(|scope| {
        let one = scope.spawn(|| first.map(|key| subdl(&key)?.search(&wanted)));
        let two = scope.spawn(|| {
            second.map(|key| {
                let wanted = Wanted { fingerprint: fingerprint(Path::new(&path)).ok().flatten(), ..wanted.clone() };
                opensubtitles(&key)?.search(&wanted)
            })
        });
        [one.join(), two.join()]
    });
    let (mut found, mut problems) = (Vec::new(), Vec::new());
    for answer in answers.into_iter().filter_map(|a| a.unwrap_or(Some(Err("The search stopped unexpectedly".into())))) {
        match answer {
            Ok(more) => found.extend(more),
            Err(e) => problems.push(e),
        }
    }
    rank(&mut found, &wanted.languages);
    found.truncate(80);
    let hits = found.iter().enumerate().map(|(i, f)| Numbered { id: format!("{turn}-{i}"), hit: f.hit.clone() }).collect();
    let mut shown = online.0.lock().unwrap_or_else(|e| e.into_inner());
    if shown.turn == turn {
        *shown = Shown { turn, video: path, wanted, found };
    }
    Ok(Results { hits, problems })
}

/// Downloads a hit, keeps it for its video and shows it, if that video is still
/// the one that is open. True when it is on the screen.
#[tauri::command(async)]
pub fn subs_attach(app: AppHandle, library: State<Library>, online: State<Online>, path: String, id: String) -> Result<bool> {
    let (found, wanted) = {
        let shown = online.0.lock().unwrap_or_else(|e| e.into_inner());
        let index = id.split_once('-').filter(|(turn, _)| *turn == shown.turn.to_string()).and_then(|(_, i)| i.parse::<usize>().ok());
        match index.and_then(|i| shown.found.get(i)) {
            Some(found) if shown.video == path => (found.clone(), shown.wanted.clone()),
            _ => return Err("This list is out of date. Search again".into()),
        }
    };
    let missing = "The key for this service was removed";
    let bytes = match &found.origin {
        Origin::SubDl(address) => subdl(&secrets::read(SUBDL).ok_or(missing)?)?.fetch(address)?,
        Origin::OpenSubtitles(id) => opensubtitles(&secrets::read(OPEN).ok_or(missing)?)?.fetch(*id)?,
    };
    let bytes = readable(package::open(bytes, &wanted, &found.hit.language)?, &found.hit.language);
    let conn = library.open()?;
    let file = keep(&conn, &library.subtitles, &path, &found, &bytes, now())?.to_string_lossy().into_owned();
    match show(&app, &path, &file, &found.hit.name, &found.hit.language) {
        Err(e) => {
            forget(&conn, &library.subtitles, &path, &file)?;
            Err(e)
        }
        shown => shown,
    }
}

/// Adds a subtitle file from the disk. It stays where it is and is only read.
#[tauri::command(async)]
pub fn subs_add_file(app: AppHandle, library: State<Library>, path: String, file: String) -> Result<bool> {
    let chosen = Path::new(&file);
    let kind = chosen.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let size = std::fs::metadata(chosen).ok().filter(|m| m.is_file()).map(|m| m.len()).ok_or("This file could not be read")?;
    // Picture subtitles are larger than text, but not without end.
    if !FILES.contains(&kind.as_str()) || size == 0 || size > LARGEST as u64 * 32 {
        return Err("This is not a subtitle file".into());
    }
    let stem = chosen.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let language = language_in(&stem);
    let shown = show(&app, &path, &file, &stem, language)?;
    remember(&library.open()?, &path, chosen, language, &stem, now())?;
    Ok(shown)
}

/// The files that were added to a video, so the UI can offer to take them off.
#[tauri::command(async)]
pub fn subs_kept(library: State<Library>, path: String) -> Result<Vec<String>> {
    Ok(kept(&library.open()?, &path)?.into_iter().map(|k| k.file).collect())
}

#[tauri::command(async)]
pub fn subs_forget(player: State<Player>, library: State<Library>, path: String, file: String) -> Result<()> {
    forget(&library.open()?, &library.subtitles, &path, &file)?;
    if let Some(id) = track_of(&player.mpv, &file) {
        player.mpv.command(&["sub-remove".into(), id.to_string()])?;
    }
    Ok(())
}

fn track_of(mpv: &Mpv, file: &str) -> Option<i64> {
    let tracks: serde_json::Value = serde_json::from_str(&mpv.get("track-list")?).ok()?;
    let track = tracks.as_array()?.iter().find(|t| t["type"] == "sub" && t["external-filename"] == file)?;
    track["id"].as_i64()
}

fn add(mpv: &Mpv, file: &str, how: &str, name: &str, language: &str) -> Result<()> {
    mpv.command(&["sub-add", file, how, name, language].map(String::from))
}

/// Puts a subtitle on the screen and waits until the player has really read it.
fn show(app: &AppHandle, video: &str, file: &str, name: &str, language: &str) -> Result<bool> {
    let player = app.state::<Player>();
    let open = || player.mpv.get("path").as_deref() == Some(video);
    if !open() {
        return Ok(false);
    }
    if let Some(id) = track_of(&player.mpv, file) {
        // Added before: read it again, the file may have changed.
        player.mpv.command(&["sub-remove".into(), id.to_string()])?;
    }
    add(&player.mpv, file, "select", name, language)?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        if !open() {
            return Ok(false);
        }
        if track_of(&player.mpv, file).is_some() {
            return Ok(true);
        }
    }
    Err("The player could not read this subtitle. Choose another".into())
}

/// Brings back what was chosen for this video before. Runs as soon as it is open.
pub fn bring_back(app: &AppHandle, video: &str) {
    let list = app.state::<Library>().open().and_then(|conn| kept(&conn, video));
    match list {
        Ok(list) => {
            let Some(player) = app.try_state::<Player>() else { return };
            let mpv = &player.mpv;
            for (i, k) in list.iter().enumerate() {
                if mpv.get("path").as_deref() != Some(video) {
                    return; // another one is open by now
                }
                // The player may have found it beside the video already.
                if let Some(id) = track_of(mpv, &k.file) {
                    if i == 0 {
                        let _ = mpv.command(&["set".into(), "sid".into(), id.to_string()]);
                    }
                    continue;
                }
                let _ = add(mpv, &k.file, if i == 0 { "select" } else { "auto" }, &k.name, &k.language);
            }
        }
        Err(e) => eprintln!("the kept subtitles could not be read: {e}"),
    }
}
