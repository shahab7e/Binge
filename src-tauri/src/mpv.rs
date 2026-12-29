//! Thin, safe-ish wrapper around libmpv, loaded at runtime: `libmpv-2.dll` next to
//! the app on Windows, the `libmpv.so.2` of the system on Linux.
//!
//! It is loaded with `libloading` instead of being linked, because the published
//! Windows builds ship a MinGW import library.

use libloading::Library;
use serde::Serialize;
use serde_json::Value;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

type Handle = *mut c_void;

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_INT64: c_int = 4;
const FORMAT_DOUBLE: c_int = 5;

const EVENT_NONE: c_int = 0;
const EVENT_SHUTDOWN: c_int = 1;
const EVENT_LOG_MESSAGE: c_int = 2;
const EVENT_START_FILE: c_int = 6;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_PROPERTY_CHANGE: c_int = 22;

#[repr(C)]
struct RawEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct RawLog {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
}

struct Api {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(Handle),
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    command_async: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    observe_property: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    request_log_messages: unsafe extern "C" fn(Handle, *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    free: unsafe extern "C" fn(*mut c_void),
    _lib: Library,
}

impl Api {
    fn load(path: &Path) -> Result<Self, String> {
        unsafe {
            let lib = Library::new(path)
                .map_err(|e| format!("could not load {}: {}", path.display(), std::error::Error::source(&e).map_or(e.to_string(), |why| why.to_string())))?;
            macro_rules! sym {
                ($name:literal) => {
                    *lib.get(concat!($name, "\0").as_bytes())
                        .map_err(|e| format!("{} is missing from libmpv: {e}", $name))?
                };
            }
            Ok(Api {
                create: sym!("mpv_create"),
                initialize: sym!("mpv_initialize"),
                terminate_destroy: sym!("mpv_terminate_destroy"),
                set_option_string: sym!("mpv_set_option_string"),
                set_property_string: sym!("mpv_set_property_string"),
                get_property_string: sym!("mpv_get_property_string"),
                command_async: sym!("mpv_command_async"),
                observe_property: sym!("mpv_observe_property"),
                request_log_messages: sym!("mpv_request_log_messages"),
                wait_event: sym!("mpv_wait_event"),
                error_string: sym!("mpv_error_string"),
                free: sym!("mpv_free"),
                _lib: lib,
            })
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Event {
    Property { name: String, value: Value },
    StartFile,
    FileLoaded { path: Option<String> },
    /// The first frame after loading or seeking is there.
    PlaybackRestart,
    /// Something the user should know while the film goes on.
    Problem { text: String },
    EndFile { reason: &'static str, error: Option<String> },
    Log { level: String, text: String },
    Shutdown,
}

/// How a property should be delivered to the UI.
#[derive(Clone, Copy)]
pub enum Kind {
    Flag,
    Int,
    Double,
    Text,
}

pub struct Mpv {
    api: Api,
    handle: Handle,
    /// False once the core is gone. Whoever uses the handle holds this for reading,
    /// so it cannot be taken away in the middle of a call.
    alive: std::sync::RwLock<bool>,
}

// libmpv's client API is documented as thread-safe for a single handle.
// `wait_event` is the exception: only the event thread calls it.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    /// Creates the core, applies `options` in order, then initialises it.
    /// An option this build does not know is reported, not fatal.
    pub fn new(dll: &Path, options: &[(&str, String)]) -> Result<(Self, Vec<String>), String> {
        let api = Api::load(dll)?;
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create returned null".into());
        }
        let mpv = Mpv { api, handle, alive: std::sync::RwLock::new(true) };
        let mut rejected = Vec::new();
        for (name, value) in options {
            let (n, v) = (cstr(name)?, cstr(value)?);
            let rc = unsafe { (mpv.api.set_option_string)(mpv.handle, n.as_ptr(), v.as_ptr()) };
            if rc < 0 {
                rejected.push(format!("{name}={value}: {}", mpv.describe(rc)));
            }
        }
        let rc = unsafe { (mpv.api.initialize)(mpv.handle) };
        if rc < 0 {
            let message = mpv.describe(rc);
            unsafe { (mpv.api.terminate_destroy)(mpv.handle) };
            return Err(format!("mpv_initialize failed: {message}"));
        }
        let level = cstr("warn")?;
        unsafe { (mpv.api.request_log_messages)(mpv.handle, level.as_ptr()) };
        Ok((mpv, rejected))
    }

    fn living(&self) -> Result<std::sync::RwLockReadGuard<'_, bool>, String> {
        let alive = self.alive.read().unwrap_or_else(|e| e.into_inner());
        if *alive { Ok(alive) } else { Err("the player has been closed".into()) }
    }

    #[cfg(target_os = "linux")]
    pub fn handle(&self) -> *mut c_void {
        self.handle
    }

    /// A function of libmpv that only one system needs.
    #[cfg(target_os = "linux")]
    pub fn symbol(&self, name: &str) -> Result<*mut c_void, String> {
        let found = unsafe { self.api._lib.get::<*mut c_void>(name.as_bytes()) };
        found.map(|f| *f).map_err(|e| format!("{name} is missing from libmpv: {e}"))
    }

    pub fn describe(&self, rc: c_int) -> String {
        unsafe { text((self.api.error_string)(rc)) }
    }

    fn check(&self, rc: c_int) -> Result<(), String> {
        if rc < 0 {
            Err(self.describe(rc))
        } else {
            Ok(())
        }
    }

    /// True for mpv 0.37 and older, as some Linux systems still bring it.
    #[cfg(target_os = "linux")]
    pub fn is_older(&self) -> bool {
        let version = self.get("mpv-version").unwrap_or_default();
        let mut parts = version.trim_start_matches("mpv").trim_start_matches([' ', 'v']).split('.').map(|n| n.parse::<u32>().ok());
        matches!((parts.next().flatten(), parts.next().flatten()), (Some(0), Some(minor)) if minor < 38)
    }

    /// Queues a command. Async so a slow network open never blocks the UI thread.
    pub fn command(&self, args: &[String]) -> Result<(), String> {
        let owned: Vec<CString> = args.iter().map(|a| cstr(a)).collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let _alive = self.living()?;
        self.check(unsafe { (self.api.command_async)(self.handle, 0, ptrs.as_ptr()) })
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let (n, v) = (cstr(name)?, cstr(value)?);
        let _alive = self.living()?;
        self.check(unsafe { (self.api.set_property_string)(self.handle, n.as_ptr(), v.as_ptr()) })
    }

    /// Structured properties such as `track-list` come back as JSON text.
    pub fn get(&self, name: &str) -> Option<String> {
        let n = cstr(name).ok()?;
        let _alive = self.living().ok()?;
        unsafe {
            let ptr = (self.api.get_property_string)(self.handle, n.as_ptr());
            if ptr.is_null() {
                return None;
            }
            let value = text(ptr);
            (self.api.free)(ptr as *mut c_void);
            Some(if name == "path" { usual_path(value) } else { value })
        }
    }

    pub fn observe(&self, name: &str, kind: Kind) -> Result<(), String> {
        let n = cstr(name)?;
        let format = match kind {
            Kind::Flag => FORMAT_FLAG,
            Kind::Int => FORMAT_INT64,
            Kind::Double => FORMAT_DOUBLE,
            Kind::Text => FORMAT_STRING,
        };
        let _alive = self.living()?;
        self.check(unsafe { (self.api.observe_property)(self.handle, 0, n.as_ptr(), format) })
    }

    /// Blocks until the next event. Must only be called from the event thread.
    pub fn wait(&self, timeout: f64) -> Option<Event> {
        unsafe {
            let raw = &*(self.api.wait_event)(self.handle, timeout);
            match raw.event_id {
                EVENT_NONE => None,
                EVENT_SHUTDOWN => Some(Event::Shutdown),
                EVENT_START_FILE => Some(Event::StartFile),
                EVENT_FILE_LOADED => Some(Event::FileLoaded { path: self.get("path") }),
                EVENT_PLAYBACK_RESTART => Some(Event::PlaybackRestart),
                EVENT_END_FILE => {
                    let end = &*(raw.data as *const RawEndFile);
                    let reason = match end.reason {
                        0 => "eof",
                        2 => "stop",
                        3 => "quit",
                        4 => "error",
                        5 => "redirect",
                        _ => "unknown",
                    };
                    let error = (end.reason == 4).then(|| self.describe(end.error));
                    Some(Event::EndFile { reason, error })
                }
                EVENT_LOG_MESSAGE => {
                    let log = &*(raw.data as *const RawLog);
                    Some(Event::Log {
                        level: text(log.level),
                        text: format!("[{}] {}", text(log.prefix), text(log.text).trim_end()),
                    })
                }
                EVENT_PROPERTY_CHANGE => {
                    let prop = &*(raw.data as *const RawProperty);
                    let value = if prop.data.is_null() {
                        Value::Null
                    } else {
                        match prop.format {
                            FORMAT_FLAG => Value::Bool(*(prop.data as *const c_int) != 0),
                            FORMAT_INT64 => Value::from(*(prop.data as *const i64)),
                            FORMAT_DOUBLE => Value::from(*(prop.data as *const f64)),
                            FORMAT_STRING => Value::String(text(*(prop.data as *const *const c_char))),
                            _ => Value::Null,
                        }
                    };
                    Some(Event::Property { name: text(prop.name), value })
                }
                _ => None,
            }
        }
    }

    /// Tears the core down. Call once, from the event thread, after `Shutdown`.
    pub fn destroy(&self) {
        let mut alive = self.alive.write().unwrap_or_else(|e| e.into_inner());
        if !std::mem::replace(&mut *alive, false) {
            return;
        }
        unsafe { (self.api.terminate_destroy)(self.handle) };
    }
}

/// Long paths come back with a `\\?\` in front, a spelling nothing else here uses.
fn usual_path(path: String) -> String {
    if !cfg!(windows) {
        return path;
    }
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    path.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(path)
}

fn cstr(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "text contains a NUL byte".to_string())
}

unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(windows)]
    fn long_paths_have_their_usual_spelling() {
        let of = |p: &str| super::usual_path(p.to_string());
        assert_eq!(of(r"\\?\C:\a\b.mkv"), r"C:\a\b.mkv");
        assert_eq!(of(r"\\?\UNC\nas\films\b.mkv"), r"\\nas\films\b.mkv");
        assert_eq!(of(r"C:\a.mkv"), r"C:\a.mkv");
    }
}
