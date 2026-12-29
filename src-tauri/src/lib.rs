mod api;
mod artwork;
#[cfg(target_os = "linux")]
mod awake;
mod catalog;
mod identity;
mod library;
mod links;
mod metadata;
mod mpv;
mod naming;
mod online_subs;
mod secrets;
mod shots;
mod subtitles;
mod update;
#[cfg(windows)]
mod video_window;
#[cfg(target_os = "linux")]
#[path = "video_area.rs"]
mod video_window;

use api::{ArtworkPool, Library};
use artwork::Artwork;
use mpv::{Event, Kind, Mpv};
use serde::Serialize;
use serde_json::Value;
use shots::Shots;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtitles::{Settings, Style};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use video_window::VideoWindow;

struct Player {
    mpv: Arc<Mpv>,
    video: VideoWindow,
    closing: AtomicBool,
}

/// Commands the UI may send. mpv can also run programs and write files, so
/// everything not listed here is refused.
const COMMANDS: &[&str] = &[
    "loadfile", "stop", "seek", "cycle", "frame-step", "frame-back-step", "sub-add", "audio-add",
    "playlist-next", "playlist-prev",
];

/// Properties the UI may change.
const WRITABLE: &[&str] = &[
    "pause", "volume", "mute", "speed", "aid", "sid", "secondary-sid", "chapter", "sub-delay",
    "audio-delay", "sub-scale", "sub-pos", "sub-codepage", "sub-visibility", "panscan", "video-zoom",
    "keepaspect", "deinterlace",
];

/// Choices made for one video. The next one starts without them.
const PER_FILE: &str = "speed,sub-delay,audio-delay,panscan,video-zoom,keepaspect,deinterlace";

const OBSERVED: &[(&str, Kind)] = &[
    ("pause", Kind::Flag),
    ("time-pos", Kind::Double),
    ("duration", Kind::Double),
    ("volume", Kind::Double),
    ("mute", Kind::Flag),
    ("speed", Kind::Double),
    ("sub-delay", Kind::Double),
    ("audio-delay", Kind::Double),
    ("panscan", Kind::Double),
    ("video-zoom", Kind::Double),
    ("keepaspect", Kind::Flag),
    ("deinterlace", Kind::Text),
    ("chapter", Kind::Int),
    ("aid", Kind::Text),
    ("sid", Kind::Text),
    ("track-list", Kind::Text),
    ("chapter-list", Kind::Text),
    ("seeking", Kind::Flag),
    ("paused-for-cache", Kind::Flag),
    ("eof-reached", Kind::Flag),
];

/// Picture and sound quality settings live here, in one place.
fn mpv_options(video: Vec<(&'static str, String)>, fonts: Option<PathBuf>, cache: PathBuf) -> Vec<(&'static str, String)> {
    let mut options = video;
    let usual = [
        ("keep-open", "yes"),
        ("reset-on-next-file", PER_FILE),
        ("idle", "yes"),
        ("demuxer-max-bytes", "400MiB"),
        ("demuxer-max-back-bytes", "100MiB"),
        // Subtitles: pick up files next to the video, prefer Persian.
        ("sub-auto", "fuzzy"),
        ("sub-file-paths", if cfg!(windows) { "subs;subtitles" } else { "subs:subtitles" }),
        ("slang", "fas,per,fa"),
        // Text that is not valid UTF-8 is read as Windows-1256, the encoding of
        // older Persian subtitles. mpv's own guessing gets short files wrong.
        ("sub-codepage", "cp1256"),
        // The web UI draws every control, so mpv's own are off.
        ("osc", "no"),
        ("osd-level", "0"),
        ("osd-bar", "no"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        ("input-cursor", "no"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("terminal", "no"),
    ];
    options.extend(usual.map(|(name, value)| (name, value.to_string())));
    // The programs that scale and colour the picture take the graphics driver up to
    // a second to build. Kept here, they are built once, not for every film.
    options.push(("gpu-shader-cache", "yes".into()));
    options.push(("gpu-shader-cache-dir", cache.to_string_lossy().into_owned()));
    if let Some(dir) = fonts {
        options.push(("sub-fonts-dir", dir.to_string_lossy().into_owned()));
    }
    if let Ok(path) = std::env::var("BINGE_MPV_LOG") {
        options.push(("log-file", path));
    }
    options
}

/// Linux has libmpv as a package of its own, which the installer asks for.
#[cfg(target_os = "linux")]
fn find_libmpv(_: &AppHandle) -> Result<PathBuf, String> {
    Ok("libmpv.so.2".into())
}

#[cfg(windows)]
fn find_libmpv(app: &AppHandle) -> Result<PathBuf, String> {
    let bundled = app.path().resource_dir().ok().map(|dir| dir.join("libmpv-2.dll"));
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("mpv").join("libmpv-2.dll");
    bundled
        .into_iter()
        .chain([source])
        .find(|path| path.is_file())
        .ok_or_else(|| "libmpv-2.dll was not found next to the app".to_string())
}

/// The fonts shipped with the app: next to it, or in the source tree while developing.
fn find_fonts(app: &AppHandle) -> Option<PathBuf> {
    let bundled = app.path().resource_dir().ok().map(|dir| dir.join("fonts"));
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("public").join("fonts");
    bundled.into_iter().chain([source]).find(|dir| dir.is_dir())
}

fn start_player(app: &AppHandle, cache: PathBuf) -> Result<Player, String> {
    let window = app.get_webview_window("main").ok_or("the main window is missing")?;
    let video = VideoWindow::new(&window)?;
    let (mpv, rejected) = Mpv::new(&find_libmpv(app)?, &mpv_options(video.options(), find_fonts(app), cache))?;
    for option in rejected {
        eprintln!("mpv rejected an option: {option}");
    }
    video.attach(&mpv)?;
    for (name, kind) in OBSERVED {
        mpv.observe(name, *kind).map_err(|e| format!("{name}: {e}"))?;
    }
    if let Err(e) = app.state::<Settings>().subtitles().apply(&mpv) {
        eprintln!("the subtitle style was not applied: {e}");
    }
    let mpv = Arc::new(mpv);
    spawn_event_loop(app.clone(), mpv.clone());
    Ok(Player { mpv, video, closing: AtomicBool::new(false) })
}

/// Remembers how far the current file was watched. It lives next to the event
/// loop, not in the UI, so the position is kept even when the app is closed
/// in the middle of a film.
#[derive(Default)]
struct Watching {
    path: Option<String>,
    position: f64,
    duration: f64,
    saved: Option<Instant>,
    /// The user has been told that this file's position cannot be kept.
    told: bool,
}

impl Watching {
    const EVERY: Duration = Duration::from_secs(10);

    fn follow(&mut self, app: &AppHandle, event: &Event) {
        match event {
            Event::FileLoaded { path } => {
                let path = path.clone();
                if let Some(path) = path.clone() {
                    // On its own: a subtitle on a sleeping network drive must not hold up the film.
                    let app = app.clone();
                    std::thread::spawn(move || online_subs::commands::bring_back(&app, &path));
                }
                *self = Watching { path, saved: Some(Instant::now()), ..Default::default() };
            }
            Event::Property { name, value } => match (name.as_str(), value) {
                ("time-pos", Value::Number(n)) => {
                    self.position = n.as_f64().unwrap_or(self.position);
                    if self.saved.is_some_and(|at| at.elapsed() >= Self::EVERY) {
                        self.save(app);
                    }
                }
                ("duration", Value::Number(n)) => self.duration = n.as_f64().unwrap_or(0.0),
                ("pause" | "eof-reached", Value::Bool(true)) => self.save(app),
                _ => {}
            },
            Event::EndFile { .. } | Event::Shutdown => {
                self.save(app);
                self.path = None;
            }
            _ => {}
        }
    }

    fn save(&mut self, app: &AppHandle) {
        // Position 0 is what mpv reports before the first frame; there is nothing to keep.
        let (Some(path), true) = (&self.path, self.position > 0.0) else { return };
        self.saved = Some(Instant::now());
        let result = app
            .state::<Library>()
            .open()
            .and_then(|conn| catalog::save_progress(&conn, path, self.position, self.duration, api::now()));
        if let Err(e) = result {
            eprintln!("could not save the watch position: {e}");
            if !std::mem::replace(&mut self.told, true) {
                let _ = app.emit("mpv", &Event::Problem { text: "Your place in this video cannot be saved".into() });
            }
        }
    }
}

fn spawn_event_loop(app: AppHandle, mpv: Arc<Mpv>) {
    std::thread::spawn(move || {
        let mut last_time: Option<Instant> = None;
        let mut paused = false;
        let mut watching = Watching::default();
        #[cfg(target_os = "linux")]
        let mut awake = awake::Awake::new();
        loop {
            let Some(event) = mpv.wait(-1.0) else { continue };
            watching.follow(&app, &event);
            #[cfg(target_os = "linux")]
            match &event {
                Event::PlaybackRestart => awake.set(!paused),
                Event::Property { name, value } if name == "pause" => awake.set(value == &Value::Bool(false) && watching.path.is_some()),
                Event::EndFile { .. } => awake.set(false),
                _ => {}
            }
            match &event {
                Event::Shutdown => {
                    video_window::detach(&app);
                    mpv.destroy();
                    app.exit(0);
                    return;
                }
                // Fires on every frame; the UI needs only a few updates a second.
                Event::Property { name, .. } if name == "time-pos" => {
                    // Not while paused: then every one of them may be the last.
                    if !paused && last_time.is_some_and(|at| at.elapsed() < Duration::from_millis(200)) {
                        continue;
                    }
                    last_time = Some(Instant::now());
                }
                Event::Property { name, value } if name == "pause" => paused = value == &Value::Bool(true),
                // Where a seek has really arrived. The update before it may have been left out.
                Event::PlaybackRestart => {
                    if let Some(at) = mpv.get("time-pos").and_then(|t| t.parse::<f64>().ok()) {
                        let _ = app.emit("mpv", &Event::Property { name: "time-pos".into(), value: Value::from(at) });
                    }
                }
                Event::Log { level, text } => eprintln!("mpv {level}: {text}"),
                _ => {}
            }
            let _ = app.emit("mpv", &event);
        }
    });
}

#[tauri::command]
fn player_command(player: State<Player>, args: Vec<String>) -> Result<(), String> {
    match args.first() {
        Some(name) if COMMANDS.contains(&name.as_str()) => {
            // The place in the playlist, before the options, came with mpv 0.38.
            #[cfg(target_os = "linux")]
            let args = if name == "loadfile" && args.len() > 4 && player.mpv.is_older() { [&args[..3], &args[4..]].concat() } else { args };
            player.mpv.command(&args)
        }
        Some(name) => Err(format!("command not allowed: {name}")),
        None => Err("empty command".into()),
    }
}

#[tauri::command]
fn player_set(player: State<Player>, name: String, value: String) -> Result<(), String> {
    if !WRITABLE.contains(&name.as_str()) {
        return Err(format!("property not allowed: {name}"));
    }
    // Queued: while a film starts, the player answers late, and this runs on the
    // thread that also moves the window.
    player.mpv.command(&["set".into(), name, value])
}

/// Sets up the graphics card ahead of the first film and keeps it ready between
/// films. Asked for by the page once it stands, so that opening Binge does not wait.
/// Between films it also starts over with a small output: after a 4K film the old one
/// holds on to half a gigabyte of graphics memory.
#[tauri::command(async)]
fn player_warm(player: State<Player>) -> Result<(), String> {
    if player.mpv.get("path").is_some() {
        return Ok(());
    }
    for value in ["no", "yes"] {
        player.mpv.command(&["set", "force-window", value].map(String::from))?;
    }
    Ok(())
}

/// Why a video could not be opened, as far as the system can tell.
#[tauri::command(async)]
fn player_why(path: String) -> Option<&'static str> {
    match std::fs::File::open(&path) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some("The file is not there any more, or its drive is not connected."),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Some(if cfg!(windows) { "Windows does not allow this file to be read." } else { "You are not allowed to read this file." }),
        Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => Some("Another program is using this file."),
        Err(_) => Some("The file cannot be reached right now."),
    }
}

/// The settings that outlive a file, as they are now. The player outlives its
/// screen, and mpv reports only changes, so a new screen has to ask once.
#[tauri::command(async)]
fn player_state(player: State<Player>) -> std::collections::BTreeMap<&'static str, Value> {
    OBSERVED
        .iter()
        .filter(|(name, _)| ["volume", "mute"].contains(name) || PER_FILE.split(',').any(|n| n == *name))
        .map(|(name, kind)| (*name, player.mpv.get(name).map_or(Value::Null, |text| typed(*kind, text))))
        .collect()
}

fn typed(kind: Kind, text: String) -> Value {
    match kind {
        Kind::Flag => Value::Bool(text == "yes"),
        Kind::Int => text.parse::<i64>().map_or(Value::Null, Value::from),
        Kind::Double => text.parse::<f64>().map_or(Value::Null, Value::from),
        Kind::Text => Value::String(text),
    }
}

/// What is really happening on the video and audio path, for the info panel.
#[derive(Serialize)]
struct Stats {
    values: std::collections::BTreeMap<&'static str, Option<String>>,
}

#[tauri::command(async)]
fn player_stats(player: State<Player>) -> Stats {
    const NAMES: &[&str] = &[
        "mpv-version",
        "current-vo",
        "current-gpu-context",
        "hwdec-current",
        "video-codec",
        "video-params",
        "video-target-params",
        "video-bitrate",
        "container-fps",
        "estimated-vf-fps",
        "display-fps",
        "frame-drop-count",
        "decoder-frame-drop-count",
        "mistimed-frame-count",
        "vo-delayed-frame-count",
        "avsync",
        "audio-codec",
        "audio-params",
        "audio-out-params",
        "current-ao",
        "demuxer-cache-duration",
        "sub-text",
        "sub-pos",
        "osd-dimensions",
        "time-pos",
    ];
    Stats { values: NAMES.iter().map(|name| (*name, player.mpv.get(name))).collect() }
}

#[tauri::command]
fn subtitle_style(settings: State<Settings>) -> Style {
    settings.subtitles()
}

/// Shows the new style at once, on whatever is playing, and keeps it.
#[tauri::command(async)]
fn subtitle_set(player: State<Player>, settings: State<Settings>, style: Style) -> Result<Style, String> {
    let style = settings.set_subtitles(style)?;
    style.apply(&player.mpv)?;
    Ok(style)
}

#[tauri::command(async)]
fn subtitle_fonts() -> subtitles::Fonts {
    subtitles::fonts()
}

/// A file passed on the command line, e.g. from "Open with" in the file manager.
#[tauri::command]
fn startup_file() -> Option<String> {
    std::env::args_os()
        .nth(1)
        .and_then(|file| std::path::absolute(file).ok())
        .filter(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

fn set_up(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // BINGE_DATA keeps test runs away from the real library.
    let (data, cache) = match std::env::var_os("BINGE_DATA").map(PathBuf::from) {
        Some(dir) => (dir.clone(), dir),
        None => (app.path().app_local_data_dir()?, app.path().app_cache_dir()?),
    };
    let library = Library::new(&data)?;
    if let Some(file) = &library.damaged {
        say_why(&format!("The library file was damaged, so Binge starts with an empty one.\n\nYour videos are untouched. Add your folders again in Settings. The damaged file was kept as\n{}", file.display()));
    }
    app.manage(library);
    app.manage(Settings::load(&data));
    app.manage(online_subs::commands::Online::default());
    app.manage(Shots::new(find_libmpv(app.handle())?, cache.join("artwork")));
    app.manage(ArtworkPool::new(app.handle().clone(), Artwork::new(cache.join("artwork"))?));
    #[cfg(windows)]
    no_browser_keys(app.handle());
    let player = start_player(app.handle(), cache.join("shaders"))?;
    app.manage(player);
    Ok(())
}

/// WebKit on Linux has none of them.
/// Ctrl P prints, F5 reloads, Ctrl F finds: keys of the browser part that make no
/// sense in a player. The page refuses them as well, but not before it is ready.
#[cfg(windows)]
fn no_browser_keys(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let done = window.with_webview(|view| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
        use windows_core::Interface;
        let switch = || -> windows_core::Result<()> {
            unsafe {
                let settings = view.controller().CoreWebView2()?.Settings()?;
                settings.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)
            }
        };
        if let Err(e) = switch() {
            eprintln!("the browser keys stay on: {e}");
        }
    });
    if let Err(e) = done {
        eprintln!("the browser keys stay on: {e}");
    }
}

#[cfg(target_os = "linux")]
fn say_why(text: &str) {
    use gtk::prelude::*;
    eprintln!("{text}");
    if std::env::var_os("BINGE_DATA").is_none() {
        let note = gtk::MessageDialog::new(None::<&gtk::Window>, gtk::DialogFlags::MODAL, gtk::MessageType::Error, gtk::ButtonsType::Close, text);
        note.set_title("Binge");
        note.run();
        note.close();
    }
}

#[cfg(windows)]
fn say_why(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    eprintln!("{text}");
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    if std::env::var_os("BINGE_DATA").is_none() {
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Binge").as_ptr(), MB_OK | MB_ICONERROR) };
    }
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // Two copies would get in each other's way. The second hands over its file and
    // ends. Test runs have a data folder of their own and may run side by side.
    if std::env::var_os("BINGE_DATA").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, folder| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            if let Some(file) = args.get(1).map(|a| PathBuf::from(folder).join(a)).filter(|p| p.is_file()) {
                let _ = app.emit("open-file", file.to_string_lossy().into_owned());
            }
        }));
    }
    #[cfg(windows)]
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .manage(update::Waiting::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            player_command,
            player_set,
            player_state,
            player_why,
            player_warm,
            links::open_link,
            links::default_player,
            update::update_about,
            update::update_fetch,
            update::update_install,
            player_stats,
            startup_file,
            subtitle_style,
            subtitle_set,
            subtitle_fonts,
            online_subs::commands::subs_setup,
            online_subs::commands::subs_set_key,
            online_subs::commands::subs_set_languages,
            online_subs::commands::subs_query,
            online_subs::commands::subs_search,
            online_subs::commands::subs_attach,
            online_subs::commands::subs_add_file,
            online_subs::commands::subs_kept,
            online_subs::commands::subs_forget,
            api::library_sources,
            api::library_add,
            api::library_remove,
            api::library_cards,
            api::library_resume,
            api::library_details,
            api::library_set_watched,
            api::library_start_position,
            api::library_refresh,
            api::library_people,
            api::library_set_poster,
            api::tmdb_has_key,
            api::tmdb_set_key,
            api::match_search,
            api::match_fix
        ])
        .register_asynchronous_uri_scheme_protocol("art", |context, request, responder| {
            context.app_handle().state::<ArtworkPool>().request(request.uri().path().to_string(), responder);
        })
        .setup(|app| {
            if let Err(e) = set_up(app) {
                // There is no window yet, and a program that simply does not open is no help.
                say_why(&format!("Binge could not start.\n\n{e}"));
                std::process::exit(1);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let Some(player) = window.try_state::<Player>() else { return };
            match event {
                WindowEvent::Resized(size) => player.video.resize(size.width, size.height),
                WindowEvent::CloseRequested { api, .. } => {
                    // Let mpv shut down first; the event loop then exits the app.
                    if !player.closing.swap(true, Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window.hide();
                        // Whatever may hold it up, a closed Binge does not stay in the background.
                        std::thread::spawn(|| {
                            std::thread::sleep(Duration::from_secs(6));
                            std::process::exit(0);
                        });
                        if player.mpv.command(&["quit".to_string()]).is_err() {
                            window.app_handle().exit(1);
                        }
                    }
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("Binge could not start");
}
