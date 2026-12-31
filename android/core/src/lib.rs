//! The part of Binge that knows what a file is: the same code the desktop version
//! uses, so a name is read the same way everywhere. Kotlin lists the files, plays
//! them and shows the pictures; one function with JSON on both sides connects the two.

#![allow(dead_code)]

#[path = "../../../src-tauri/src/catalog.rs"]
mod catalog;
#[path = "../../../src-tauri/src/library.rs"]
mod library;
#[path = "../../../src-tauri/src/metadata.rs"]
mod metadata;
#[path = "../../../src-tauri/src/naming.rs"]
mod naming;
#[path = "../../../src-tauri/src/online_subs/mod.rs"]
mod online_subs;
/// The shared code asks here for the time.
mod api {
    pub use super::now;
}

use metadata::Tmdb;
use online_subs::{opensubtitles::OpenSubtitles, subdl::SubDl, Found, Origin, Wanted};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, Once};
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, String>;

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
static DONE: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);
/// The last search for subtitles: its number, the video, what was wanted, and what was found.
static SHOWN: Mutex<(usize, String, Option<Wanted>, Vec<Found>)> = Mutex::new((0, String::new(), None, Vec::new()));

/// Mozilla's list, because Android keeps its own where only Java finds it.
pub(crate) fn certificates() -> Vec<reqwest::Certificate> {
    webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().filter_map(|c| reqwest::Certificate::from_der(c).ok()).collect()
}

pub(crate) fn encryption() {
    static TLS: Once = Once::new();
    #[allow(deprecated)]
    TLS.call_once(|| drop(rustls::crypto::ring::default_provider().install_default()));
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn open() -> Result<Connection> {
    let file = FILE.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("the library is not open")?;
    library::open(&file)
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Wish {
    Open { dir: PathBuf },
    Sources,
    Add { path: PathBuf },
    Remove { id: i64 },
    /// What was found in a place: path, size, modified.
    Absorb { id: i64, files: Vec<(PathBuf, i64, i64)>, unreadable: Vec<PathBuf> },
    Cards,
    Resume,
    Details { id: i64 },
    Start { path: String },
    Progress { path: String, position: f64, duration: f64 },
    Watched { paths: Vec<String>, watched: bool },
    Check { key: String },
    Enrich { key: String },
    Status,
    /// The titles somebody took part in.
    Person { name: String },
    SubsCheck { service: String, key: String },
    SubsQuery { path: String },
    SubsSearch { path: String, text: Option<String>, languages: Vec<String>, subdl: Option<String>, opensubtitles: Option<String>, fingerprint: Option<String> },
    SubsGet { path: String, id: String, subdl: Option<String>, opensubtitles: Option<String> },
    SubsKept { path: String },
}

fn search(path: String, text: Option<String>, languages: Vec<String>, subdl: Option<String>, open_key: Option<String>, fingerprint: Option<String>) -> Result<Value> {
    if subdl.is_none() && open_key.is_none() {
        return Err("Add a key for SubDL or OpenSubtitles first".into());
    }
    let mut wanted = online_subs::describe(&open()?, &path)?;
    wanted.languages = languages.into_iter().filter(|l| online_subs::LANGUAGES.iter().any(|(code, ..)| code == l)).collect();
    if let Some(text) = text.map(|t| t.trim().chars().take(200).collect::<String>()).filter(|t| !t.is_empty() && *t != wanted.text) {
        (wanted.text, wanted.tmdb_id, wanted.year) = (text, None, None);
    }
    let answers = std::thread::scope(|scope| {
        let one = scope.spawn(|| subdl.map(|key| SubDl::new(&key)?.search(&wanted)));
        let two = scope.spawn(|| open_key.map(|key| OpenSubtitles::new(&key)?.search(&Wanted { fingerprint, ..wanted.clone() })));
        [one.join(), two.join()]
    });
    let (mut found, mut problems) = (Vec::new(), Vec::new());
    for answer in answers.into_iter().filter_map(|a| a.unwrap_or(Some(Err("The search stopped unexpectedly".into())))) {
        match answer {
            Ok(more) => found.extend(more),
            Err(e) => problems.push(e),
        }
    }
    online_subs::rank(&mut found, &wanted.languages);
    found.truncate(60);
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let turn = shown.0 + 1;
    let hits: Vec<Value> = found.iter().enumerate().map(|(i, f)| json!({ "id": format!("{turn}-{i}"), "hit": f.hit })).collect();
    *shown = (turn, path, Some(wanted), found);
    Ok(json!({ "hits": hits, "problems": problems }))
}

fn get(path: String, id: String, subdl: Option<String>, open_key: Option<String>) -> Result<Value> {
    let (found, wanted) = {
        let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        let index = id.split_once('-').filter(|(turn, _)| *turn == shown.0.to_string()).and_then(|(_, i)| i.parse::<usize>().ok());
        match (index.and_then(|i| shown.3.get(i)), &shown.2) {
            (Some(found), Some(wanted)) if shown.1 == path => (found.clone(), wanted.clone()),
            _ => return Err("This list is out of date. Search again".into()),
        }
    };
    let missing = "The key for this service was removed";
    let bytes = match &found.origin {
        Origin::SubDl(address) => SubDl::new(&subdl.ok_or(missing)?)?.fetch(address)?,
        Origin::OpenSubtitles(id) => OpenSubtitles::new(&open_key.ok_or(missing)?)?.fetch(*id)?,
    };
    let language = &found.hit.language;
    let bytes = online_subs::readable(online_subs::package::open(bytes, &wanted, language)?, language);
    let dir = FILE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|f| f.parent().map(|p| p.join("subtitles"))).ok_or("the library is not open")?;
    value(online_subs::keep(&open()?, &dir, &path, &found, &bytes, now())?)
}

fn value<T: serde::Serialize>(v: T) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn answer(wish: Wish) -> Result<Value> {
    match wish {
        Wish::Open { dir } => {
            encryption();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join("library.db");
            let damaged = library::open_or_replace(&file)?;
            *FILE.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
            value(damaged)
        }
        Wish::Sources => {
            let rows: Vec<Value> = open()?
                .prepare("SELECT id, path FROM sources ORDER BY path")
                .and_then(|mut q| q.query_map([], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "path": r.get::<_, String>(1)? })))?.collect())
                .map_err(|e| e.to_string())?;
            value(rows)
        }
        Wish::Add { path } => value(library::add_place(&open()?, &path)?),
        Wish::Remove { id } => value(library::remove_source(&open()?, id)?),
        Wish::Absorb { id, files, unreadable } => value(library::absorb(&mut open()?, id, files, unreadable)?),
        Wish::Cards => value(catalog::cards(&open()?)?),
        Wish::Resume => value(catalog::resume(&open()?)?),
        Wish::Details { id } => value(catalog::details(&open()?, id)?),
        Wish::Start { path } => value(catalog::start_position(&open()?, &path)?),
        Wish::Progress { path, position, duration } => value(catalog::save_progress(&open()?, &path, position, duration, now())?),
        Wish::Watched { paths, watched } => value(catalog::set_watched(&open()?, &paths, watched, now())?),
        // Null for a good key. If TMDB cannot be asked, that says nothing about the key: the reason is the answer, not an error.
        Wish::Check { key } => match Tmdb::new(&key).and_then(|t| t.check()) {
            Err(metadata::Fail::Offline(why)) => value(why),
            other => value(other.map_err(|e| e.to_string())?),
        },
        Wish::Enrich { key } => {
            let step = |done, total| {
                DONE.store(done, Ordering::Relaxed);
                TOTAL.store(total, Ordering::Relaxed);
                true
            };
            let done = Tmdb::new(&key).and_then(|t| metadata::enrich(&open().map_err(metadata::Fail::Other)?, &t, step));
            TOTAL.store(0, Ordering::Relaxed);
            value(done.map_err(|e| e.to_string())?)
        }
        Wish::Person { name } => {
            let everyone = catalog::people(&open()?, &name)?;
            value(everyone.into_iter().find(|p| p.name.to_lowercase() == name.to_lowercase()).map(|p| p.titles).unwrap_or_default())
        }
        Wish::SubsCheck { service, key } => value(if service == "subdl" { SubDl::new(&key)?.check()? } else { OpenSubtitles::new(&key)?.check()? }),
        Wish::SubsQuery { path } => {
            let w = online_subs::describe(&open()?, &path)?;
            Ok(json!({ "text": w.text, "year": w.year, "season": w.season, "episode": w.episode }))
        }
        Wish::SubsSearch { path, text, languages, subdl, opensubtitles, fingerprint } => search(path, text, languages, subdl, opensubtitles, fingerprint),
        Wish::SubsGet { path, id, subdl, opensubtitles } => get(path, id, subdl, opensubtitles),
        Wish::SubsKept { path } => value(online_subs::kept(&open()?, &path)?),
        Wish::Status => Ok(json!({ "done": DONE.load(Ordering::Relaxed), "total": TOTAL.load(Ordering::Relaxed) })),
    }
}

/// `{"ok": …}` or `{"err": "…"}`.
pub fn ask(wish: &str) -> String {
    let reply = serde_json::from_str(wish).map_err(|e| e.to_string()).and_then(answer);
    match reply {
        Ok(ok) => json!({ "ok": ok }),
        Err(err) => json!({ "err": err }),
    }
    .to_string()
}

#[no_mangle]
pub extern "system" fn Java_io_github_shahab7e_binge_Core_ask<'a>(mut env: jni::JNIEnv<'a>, _: jni::objects::JClass<'a>, wish: jni::objects::JString<'a>) -> jni::sys::jstring {
    let wish: String = env.get_string(&wish).map(Into::into).unwrap_or_default();
    env.new_string(ask(&wish)).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_library_from_a_server() {
        let dir = std::env::temp_dir().join(format!("binge-core-{}", std::process::id()));
        let ask = |wish: serde_json::Value| -> serde_json::Value { serde_json::from_str(&super::ask(&wish.to_string())).unwrap() };
        assert!(ask(serde_json::json!({ "do": "open", "dir": dir }))["err"].is_null());
        let id = ask(serde_json::json!({ "do": "add", "path": "/smb/nas/films" }))["ok"].as_i64().unwrap();
        let film = "/smb/nas/films/Heat.1995.2160p.HDR.mkv";
        let report = ask(serde_json::json!({ "do": "absorb", "id": id, "files": [[film, 9, 1]], "unreadable": [] }));
        assert_eq!(report["ok"]["added"], 1);
        assert_eq!(ask(serde_json::json!({ "do": "cards" }))["ok"][0]["title"], "Heat");
        ask(serde_json::json!({ "do": "progress", "path": film, "position": 700.0, "duration": 9000.0 }));
        assert_eq!(ask(serde_json::json!({ "do": "start", "path": film }))["ok"], 700.0);
        assert_eq!(ask(serde_json::json!({ "do": "resume" }))["ok"].as_array().unwrap().len(), 1);
        assert_eq!(ask(serde_json::json!({ "do": "subs_query", "path": film }))["ok"]["year"], 1995);
        assert!(ask(serde_json::json!({ "do": "subs_search", "path": film, "languages": ["fa"] }))["err"].is_string());
        assert!(ask(serde_json::json!({ "do": "subs_get", "path": film, "id": "0-0" }))["err"].is_string());
        assert_eq!(ask(serde_json::json!({ "do": "subs_kept", "path": film }))["ok"].as_array().unwrap().len(), 0);
        assert_eq!(ask(serde_json::json!({ "do": "person", "name": "Nobody" }))["ok"].as_array().unwrap().len(), 0);
        assert!(ask(serde_json::json!({ "do": "nothing" }))["err"].is_string());
        let _ = std::fs::remove_dir_all(dir);
    }
}
