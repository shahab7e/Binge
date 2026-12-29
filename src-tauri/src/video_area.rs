//! The surface mpv draws into on Linux, on X11 and Wayland alike.
//!
//! A `GtkGLArea` fills the window and the transparent WebKit view lies on top of
//! it, so the controls show over live video. mpv hands every frame to the area
//! through its render API; it never opens a window of its own.

use crate::mpv::Mpv;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, WebviewWindow};

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
const API_TYPE: c_int = 1;
const OPENGL_INIT: c_int = 2;
const OPENGL_FBO: c_int = 3;
const FLIP_Y: c_int = 4;
const X11_DISPLAY: c_int = 8;
const WL_DISPLAY: c_int = 9;
const BLOCK_FOR_TARGET_TIME: c_int = 12;

type GetProc = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

#[repr(C)]
struct OpenGlInit {
    get_proc_address: GetProc,
    context: *mut c_void,
    /// Read by older versions of libmpv only.
    extra_extensions: *const c_char,
}

#[repr(C)]
struct Fbo {
    fbo: c_int,
    width: c_int,
    height: c_int,
    internal_format: c_int,
}

struct Screen {
    area: gtk::GLArea,
    context: *mut c_void,
    render: unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
    get_integer: unsafe extern "C" fn(u32, *mut c_int),
}

thread_local! {
    /// Lives on the main thread, the only one that may touch GTK.
    static AREA: RefCell<Option<gtk::GLArea>> = const { RefCell::new(None) };
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}
/// A frame has been asked for and is not drawn yet.
static ASKED: AtomicBool = AtomicBool::new(false);
/// Milliseconds the last frame took to draw.
static TOOK: AtomicU64 = AtomicU64::new(0);
/// Drawing that takes longer than this leaves the page too little time.
const LONG: u64 = 14;

pub struct VideoWindow;

impl VideoWindow {
    /// Puts the video area under the page. Must be called on the main thread.
    pub fn new(window: &WebviewWindow) -> Result<Self, String> {
        let column = window.default_vbox().map_err(|e| e.to_string())?;
        let overlay = gtk::Overlay::new();
        let area = gtk::GLArea::new();
        area.set_auto_render(false);
        area.set_has_alpha(false);
        overlay.add(&area);
        let pages = column.children();
        for page in &pages {
            column.remove(page);
            overlay.add_overlay(page);
        }
        column.pack_start(&overlay, true, true, 0);
        overlay.show_all();
        area.realize();
        if let Some(problem) = area.error() {
            return Err(format!("the graphics driver offers no usable OpenGL: {problem}"));
        }
        if let Some(page) = pages.first() {
            page.grab_focus();
        }
        area.connect_render(|area, _| {
            ASKED.store(false, Ordering::SeqCst);
            SCREEN.with_borrow(|screen| {
                if let Some(screen) = screen {
                    let begun = Instant::now();
                    screen.draw(area);
                    TOOK.store(begun.elapsed().as_millis() as u64, Ordering::Relaxed);
                }
            });
            glib::Propagation::Stop
        });
        AREA.set(Some(area));
        // GTK has switched to the user's language by now. libmpv refuses to work
        // where a decimal point is written as a comma.
        unsafe { setlocale(LC_NUMERIC, c"C".as_ptr()) };
        Ok(VideoWindow)
    }

    pub fn options(&self) -> Vec<(&'static str, String)> {
        [
            // The name of the best settings in mpv before 0.37, then the present one.
            ("profile", "gpu-hq"),
            ("profile", "high-quality"),
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
        ]
        .map(|(name, value)| (name, value.to_string()))
        .into()
    }

    /// Joins the player and the area. Must be called on the main thread, before a video is opened.
    pub fn attach(&self, mpv: &Mpv) -> Result<(), String> {
        let area = AREA.with_borrow(|area| area.clone()).ok_or("the video area is missing")?;
        area.make_current();
        type Create = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int;
        type SetCallback = unsafe extern "C" fn(*mut c_void, unsafe extern "C" fn(*mut c_void), *mut c_void);
        unsafe {
            let create: Create = std::mem::transmute(mpv.symbol("mpv_render_context_create")?);
            let set_callback: SetCallback = std::mem::transmute(mpv.symbol("mpv_render_context_set_update_callback")?);
            let get_integer = find_gl(null_mut(), c"glGetIntegerv".as_ptr());
            if get_integer.is_null() {
                return Err("the graphics driver offers no usable OpenGL".into());
            }
            let mut init = OpenGlInit { get_proc_address: find_gl, context: null_mut(), extra_extensions: null() };
            let mut params = vec![
                Param { kind: API_TYPE, data: c"opengl".as_ptr() as *mut c_void },
                Param { kind: OPENGL_INIT, data: &mut init as *mut _ as *mut c_void },
            ];
            // Needed to take decoded pictures from the graphics card without copying them.
            // Without such a card there is nothing to take, and libva 2.20 crashes on Wayland.
            let slow = drawn_by_processor();
            if !slow {
                params.extend(display(&area));
            }
            params.push(Param { kind: 0, data: null_mut() });
            let mut context = null_mut();
            let rc = create(&mut context, mpv.handle(), params.as_mut_ptr());
            if rc < 0 {
                return Err(format!("the video output could not be set up: {}", mpv.describe(rc)));
            }
            if slow {
                // The best scaling would keep the processor so busy that the page stands still.
                for (name, value) in [("scale", "bilinear"), ("cscale", "bilinear"), ("dscale", "bilinear"), ("deband", "no"), ("dither", "no"), ("correct-downscaling", "no"), ("linear-downscaling", "no"), ("sigmoid-upscaling", "no"), ("hdr-compute-peak", "no")] {
                    let _ = mpv.set(name, value);
                }
            }
            set_callback(context, frame_ready, null_mut());
            SCREEN.set(Some(Screen {
                area,
                context,
                render: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int>(mpv.symbol("mpv_render_context_render")?),
                free: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void)>(mpv.symbol("mpv_render_context_free")?),
                get_integer: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, *mut c_int)>(get_integer),
            }));
        }
        Ok(())
    }

    /// GTK keeps the area as large as the window.
    pub fn resize(&self, _width: u32, _height: u32) {}
}

/// Takes the area away from the player, which has to happen before the player is
/// destroyed. Called from the player's own thread; waits for the main thread.
pub fn detach(app: &AppHandle) {
    let (done, wait) = std::sync::mpsc::channel();
    let asked = app.run_on_main_thread(move || {
        if let Some(screen) = SCREEN.take() {
            screen.area.make_current();
            unsafe { (screen.free)(screen.context) };
        }
        let _ = done.send(());
    });
    if asked.is_ok() {
        let _ = wait.recv_timeout(Duration::from_secs(4));
    }
}

impl Screen {
    fn draw(&self, area: &gtk::GLArea) {
        const DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
        let scale = area.scale_factor();
        let mut fbo = Fbo { fbo: 0, width: area.allocated_width() * scale, height: area.allocated_height() * scale, internal_format: 0 };
        let (mut flip, mut block): (c_int, c_int) = (1, 0);
        unsafe {
            (self.get_integer)(DRAW_FRAMEBUFFER_BINDING, &mut fbo.fbo);
            let mut params = [
                Param { kind: OPENGL_FBO, data: &mut fbo as *mut _ as *mut c_void },
                Param { kind: FLIP_Y, data: &mut flip as *mut _ as *mut c_void },
                // The page is drawn on this thread too, and must not wait for the next frame.
                Param { kind: BLOCK_FOR_TARGET_TIME, data: &mut block as *mut _ as *mut c_void },
                Param { kind: 0, data: null_mut() },
            ];
            (self.render)(self.context, params.as_mut_ptr());
        }
    }
}

/// mpv calls this from any of its threads and must not be called back from here.
unsafe extern "C" fn frame_ready(_: *mut c_void) {
    if ASKED.swap(true, Ordering::SeqCst) {
        return;
    }
    glib::MainContext::default().invoke_with_priority(glib::Priority::DEFAULT, || {
        // Slow drawing would follow slow drawing without a gap. The page, which shares
        // this thread, gets as long a turn as the film; mpv leaves out frames instead.
        let long = TOOK.load(Ordering::Relaxed);
        if long > LONG {
            glib::timeout_add_local_once(Duration::from_millis(long.min(250)), draw_next);
        } else {
            draw_next();
        }
    });
}

fn draw_next() {
    // Cleared here as well: a hidden window draws nothing, and would never ask again.
    ASKED.store(false, Ordering::SeqCst);
    AREA.with_borrow(|area| {
        if let Some(area) = area {
            area.queue_render();
        }
    });
}

/// In virtual machines and without a driver, Mesa draws on the processor.
unsafe fn drawn_by_processor() -> bool {
    const RENDERER: u32 = 0x1F01;
    let get = find_gl(null_mut(), c"glGetString".as_ptr());
    if get.is_null() {
        return true;
    }
    let get: unsafe extern "C" fn(u32) -> *const c_char = std::mem::transmute(get);
    let name = get(RENDERER);
    let name = if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().to_lowercase() };
    ["llvmpipe", "softpipe", "swrast"].iter().any(|software| name.contains(software))
}

/// The connection to the screen that GTK uses, for the graphics card's decoder.
unsafe fn display(area: &gtk::GLArea) -> Option<Param> {
    let display = area.display();
    let (kind, name) = match display.type_().name() {
        "GdkX11Display" => (X11_DISPLAY, "gdk_x11_display_get_xdisplay"),
        "GdkWaylandDisplay" => (WL_DISPLAY, "gdk_wayland_display_get_wl_display"),
        _ => return None,
    };
    let program = libloading::os::unix::Library::this();
    let get = program.get::<unsafe extern "C" fn(*mut c_void) -> *mut c_void>(name.as_bytes()).ok()?;
    let data = get(display.as_ptr() as *mut c_void);
    (!data.is_null()).then_some(Param { kind, data })
}

/// Looks up an OpenGL function the way the driver in use wants it: through EGL on
/// Wayland, through GLX on X11, and plainly in the library as a last resort.
unsafe extern "C" fn find_gl(_: *mut c_void, name: *const c_char) -> *mut c_void {
    use libloading::os::unix::Library;
    use std::sync::OnceLock;
    type Find = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    static FINDERS: OnceLock<(Vec<Find>, Option<Library>)> = OnceLock::new();
    let (finders, plain) = FINDERS.get_or_init(|| {
        let x11 = gtk::gdk::Display::default().is_some_and(|d| d.type_().name() == "GdkX11Display");
        let mut places = [("libEGL.so.1", "eglGetProcAddress"), ("libGL.so.1", "glXGetProcAddressARB")];
        if x11 {
            places.reverse();
        }
        let mut finders = Vec::new();
        for (library, function) in places {
            if let Ok(library) = Library::new(library) {
                if let Ok(find) = library.get::<Find>(function.as_bytes()) {
                    finders.push(*find);
                }
                std::mem::forget(library); // stays loaded, like the driver itself
            }
        }
        (finders, Library::new("libGL.so.1").or_else(|_| Library::new("libGLESv2.so.2")).ok())
    });
    for find in finders {
        let found = find(name);
        if !found.is_null() {
            return found;
        }
    }
    let plain = plain.as_ref().and_then(|library| library.get::<*mut c_void>(CStr::from_ptr(name).to_bytes()).ok());
    plain.map_or(null_mut(), |found| *found)
}

const LC_NUMERIC: c_int = 1;
extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
}
