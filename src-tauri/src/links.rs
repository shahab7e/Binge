//! Pages the app can open in the user's browser. The page names one; it cannot
//! hand over an address of its own.

const PAGES: &[(&str, &str)] = &[
    ("tmdb", "https://www.themoviedb.org/settings/api"),
    ("subdl", "https://subdl.com"),
    ("opensubtitles", "https://www.opensubtitles.com/en/consumers"),
    ("source", "https://github.com/shahab7e/Binge"),
    ("issues", "https://github.com/shahab7e/Binge/issues"),
];

#[tauri::command(async)]
pub fn open_link(name: String) -> Result<(), String> {
    let (_, address) = PAGES.iter().find(|(known, _)| *known == name).ok_or("there is no such page")?;
    show(address)
}

#[cfg(target_os = "linux")]
fn show(address: &str) -> Result<(), String> {
    let mut opener = std::process::Command::new("xdg-open");
    opener.arg(address);
    // An AppImage brings libraries of its own, which the browser must not pick up.
    if std::env::var_os("APPIMAGE").is_some() {
        for name in ["LD_LIBRARY_PATH", "GTK_PATH", "GDK_PIXBUF_MODULE_FILE", "GIO_MODULE_DIR", "GIO_EXTRA_MODULES", "GSETTINGS_SCHEMA_DIR", "GTK_EXE_PREFIX", "GTK_DATA_PREFIX", "GTK_IM_MODULE_FILE"] {
            opener.env_remove(name);
        }
    }
    let mut running = opener.spawn().map_err(|_| "the browser could not be opened")?;
    std::thread::spawn(move || running.wait());
    Ok(())
}

#[cfg(windows)]
fn show(address: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, address) = (wide("open"), wide(address));
    // Anything above 32 means that a browser was found.
    let answer = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), address.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    if answer as isize > 32 { Ok(()) } else { Err("the browser could not be opened".into()) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_known_pages_open() {
        assert!(super::open_link("https://example.org".into()).is_err());
        assert!(super::PAGES.iter().all(|(_, address)| address.starts_with("https://")));
    }
}
