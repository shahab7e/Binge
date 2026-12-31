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

use metadata::Tmdb;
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

/// Mozilla's list, because Android keeps its own where only Java finds it.
pub(crate) fn certificates() -> Vec<reqwest::Certificate> {
    webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().filter_map(|c| reqwest::Certificate::from_der(c).ok()).collect()
}

fn now() -> i64 {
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
}

fn value<T: serde::Serialize>(v: T) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn answer(wish: Wish) -> Result<Value> {
    match wish {
        Wish::Open { dir } => {
            static TLS: Once = Once::new();
            TLS.call_once(|| drop(rustls::crypto::ring::default_provider().install_default()));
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
        assert!(ask(serde_json::json!({ "do": "nothing" }))["err"].is_string());
        let _ = std::fs::remove_dir_all(dir);
    }
}
