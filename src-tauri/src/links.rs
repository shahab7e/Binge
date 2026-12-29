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

fn show(address: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let (verb, address) = (wide("open"), wide(address));
    // Anything above 32 means that a program for it was found.
    let answer = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), address.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    if answer as isize > 32 { Ok(()) } else { Err("the page could not be opened".into()) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Opens the page of Windows Settings where the user can make this app the one that
/// opens videos. Windows lets no app do that by itself.
#[tauri::command(async)]
pub fn default_player() -> Result<(), String> {
    use crate::identity::PRODUCT;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let (key, value) = (wide(r"Software\RegisteredApplications"), wide(PRODUCT));
    let known = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    if known != 0 {
        return Err(format!("Windows does not know this copy, because it was not installed. Run the {PRODUCT} setup file once, then try again."));
    }
    show(&format!("ms-settings:defaultapps?registeredAppUser={}", PRODUCT.replace(' ', "%20")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_known_pages_open() {
        assert!(super::open_link("https://example.org".into()).is_err());
        assert!(super::PAGES.iter().all(|(_, address)| address.starts_with("https://")));
    }
}
