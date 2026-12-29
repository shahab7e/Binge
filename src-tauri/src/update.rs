//! A newer version from GitHub: looked for and fetched in the background, put in
//! place only when the user says so. Nothing runs unless it is signed with the key
//! whose public half is built into this copy (`plugins.updater` in tauri.conf.json).
//! Without such a key the whole thing stays off. Windows only.

use serde::Serialize;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct About {
    version: String,
    /// Whether this copy looks for new versions at all.
    on: bool,
}

#[derive(Serialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Found {
    version: String,
    /// False for a copy that was not installed: its new version is fetched by hand.
    installable: bool,
}

/// What has been fetched and is waiting to be put in place.
#[derive(Default)]
pub struct Waiting {
    #[cfg(windows)]
    held: std::sync::Mutex<Option<(tauri_plugin_updater::Update, Vec<u8>)>>,
}

#[tauri::command]
pub fn update_about(app: AppHandle) -> About {
    About { version: app.package_info().version.to_string(), on: on(&app) }
}

fn on(app: &AppHandle) -> bool {
    // Test runs have a data folder of their own and stay off the network.
    let test = std::env::var_os("BINGE_DATA").is_some() && std::env::var_os("BINGE_UPDATES").is_none();
    let key = app.config().plugins.0.get("updater").and_then(|u| u.get("pubkey")).and_then(|k| k.as_str());
    cfg!(windows) && !test && key.is_some_and(|k| !k.is_empty())
}

#[tauri::command]
pub async fn update_fetch(app: AppHandle, waiting: State<'_, Waiting>) -> Result<Option<Found>, String> {
    if !on(&app) {
        return Ok(None);
    }
    #[cfg(windows)]
    return fetch(&app, &waiting).await;
    #[cfg(not(windows))]
    {
        let _ = waiting;
        Ok(None)
    }
}

#[cfg(windows)]
async fn fetch(app: &AppHandle, waiting: &Waiting) -> Result<Option<Found>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let failed = |e: tauri_plugin_updater::Error| format!("Could not look for a new version: {e}");
    if let Some((update, _)) = waiting.held.lock().map_err(|e| e.to_string())?.as_ref() {
        return Ok(Some(Found { version: update.version.clone(), installable: true }));
    }
    let updater = app.updater_builder().timeout(std::time::Duration::from_secs(1800)).build().map_err(failed)?;
    let Some(update) = updater.check().await.map_err(failed)? else { return Ok(None) };
    let version = update.version.clone();
    // The installer leaves its uninstaller next to the program. A copy without one was
    // unpacked by hand, and running the installer would only make a second Binge.
    let installed = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("uninstall.exe").is_file()));
    if installed != Some(true) {
        return Ok(Some(Found { version, installable: false }));
    }
    let bytes = update.download(|_, _| {}, || {}).await.map_err(failed)?;
    *waiting.held.lock().map_err(|e| e.to_string())? = Some((update, bytes));
    Ok(Some(Found { version, installable: true }))
}

/// Starts the installer and closes the app; the installer opens the new version.
#[tauri::command]
pub fn update_install(waiting: State<'_, Waiting>) -> Result<(), String> {
    #[cfg(windows)]
    {
        let held = waiting.held.lock().map_err(|e| e.to_string())?;
        let (update, bytes) = held.as_ref().ok_or("There is no new version waiting.")?;
        update.install(bytes).map_err(|e| format!("The new version could not be installed: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = waiting;
        Err("This system updates Binge through its own packages.".into())
    }
}
