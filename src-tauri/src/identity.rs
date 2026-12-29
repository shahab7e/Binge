//! What Windows knows this app by. The saved keys and the library folder hang on
//! this name and on `identifier` in
//! `tauri.conf.json`, so changing one leaves them behind.

/// In front of every entry in Windows Credential Manager.
pub const VAULT: &str = "Binge";
