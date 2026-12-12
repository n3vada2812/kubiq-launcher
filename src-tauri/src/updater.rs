//! Kubiq updates itself: on start (release builds) the UI asks check_update(); if
//! https://kubiq-launcher.pages.dev/updates/latest.json lists a newer version, a banner offers
//! install_update(), which downloads the installer, checks its signature against the public
//! key in tauri.conf.json (an update signed with any other key is refused), installs it and
//! restarts Kubiq. Publishing: scripts/release.ps1.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
}

/// None = Kubiq is up to date (or the update server isn't reachable: never an error popup
/// for that, Kubiq must also work offline).
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    Ok(match updater.check().await {
        Ok(Some(u)) => Some(UpdateInfo { version: u.version.clone(), current: u.current_version.clone(), notes: u.body.clone() }),
        _ => None,
    })
}

/// Progress for the sidebar banner ("update-progress" event). total = None when the server
/// doesn't say how big the file is; installing = download done, the installer is running.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
    installing: bool,
}

/// Downloads, verifies and installs the update, then restarts Kubiq. Running games keep
/// running (they are separate processes); a game waiting hidden for Schnellstart is closed.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| tr!("Update-Server nicht erreichbar: {e}", "Update server not reachable: {e}"))? else {
        return Err(tr!("Kein Update mehr verfügbar.", "No update available anymore."));
    };
    // Report progress at most every 1 % (chunks are small; thousands of events would be noise).
    let mut downloaded: u64 = 0;
    let mut last_percent: i64 = -1;
    let progress_app = app.clone();
    let done_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let percent = total.map(|t| (downloaded * 100 / t.max(1)) as i64).unwrap_or(-1);
                if percent != last_percent || total.is_none() {
                    last_percent = percent;
                    let _ = progress_app.emit("update-progress", UpdateProgress { downloaded, total, installing: false });
                }
            },
            move || {
                let _ = done_app.emit("update-progress", UpdateProgress { downloaded: 0, total: None, installing: true });
            },
        )
        .await
        .map_err(|e| tr!("Update fehlgeschlagen: {e}", "Update failed: {e}"))?;
    crate::launch::kill_all_hidden(&app);
    app.restart();
}
