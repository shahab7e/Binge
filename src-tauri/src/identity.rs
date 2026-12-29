//! What the system knows this app by. The saved keys and the library folder hang on
//! this name and on `identifier` in
//! `tauri.conf.json`, so changing one leaves them behind.

/// In front of every entry in Windows Credential Manager or the Linux keyring.
pub const VAULT: &str = "Binge";

/// The name the installer registers the app under, `productName` in `tauri.conf.json`.
#[cfg(windows)]
pub const PRODUCT: &str = "Binge";
