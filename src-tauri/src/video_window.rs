//! The native child window mpv draws into.
//!
//! It sits at the bottom of the main window's z-order, so the transparent
//! WebView2 above it can show the controls over live video. mpv keeps its own
//! swapchain, which is what makes HDR output possible.

use crate::mpv::Mpv;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, SetWindowPos, HWND_BOTTOM, SWP_NOACTIVATE, WS_CHILD,
    WS_CLIPCHILDREN, WS_DISABLED, WS_VISIBLE,
};

pub struct VideoWindow {
    hwnd: isize,
}

impl VideoWindow {
    /// Must be called on the thread that owns `window`.
    pub fn new(window: &tauri::WebviewWindow) -> Result<Self, String> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let parent = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        let hwnd = unsafe {
            let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(parent, &mut rect);
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                // Disabled: every click belongs to the web UI above it.
                // No WS_CLIPSIBLINGS: the WebView covers this window completely,
                // so Windows would clip the whole video away.
                WS_CHILD | WS_VISIBLE | WS_DISABLED | WS_CLIPCHILDREN,
                0,
                0,
                rect.right.max(1),
                rect.bottom.max(1),
                parent,
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut::<c_void>(),
            )
        };
        if hwnd.is_null() {
            return Err(format!(
                "could not create the video window: {}",
                std::io::Error::last_os_error()
            ));
        }
        let window = VideoWindow { hwnd: hwnd as isize };
        window.send_to_back();
        Ok(window)
    }

    /// How mpv reaches this window and draws into it.
    pub fn options(&self) -> Vec<(&'static str, String)> {
        vec![
            ("profile", "high-quality".into()),
            ("vo", "gpu-next".into()),
            ("gpu-api", "d3d11".into()),
            ("hwdec", "d3d11va,auto-safe".into()),
            ("target-colorspace-hint", "auto".into()),
            ("wid", self.hwnd.to_string()),
        ]
    }

    /// `wid` has told mpv everything already.
    pub fn attach(&self, _: &Mpv) -> Result<(), String> {
        Ok(())
    }

    pub fn resize(&self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return; // minimised
        }
        unsafe {
            SetWindowPos(
                self.hwnd as HWND,
                HWND_BOTTOM,
                0,
                0,
                width as i32,
                height as i32,
                SWP_NOACTIVATE,
            );
        }
    }

    fn send_to_back(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOSIZE};
        unsafe {
            SetWindowPos(
                self.hwnd as HWND,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

/// The window thread keeps pumping messages while mpv closes, which mpv needs in
/// order to close its child window.
pub fn detach(_: &tauri::AppHandle) {}
