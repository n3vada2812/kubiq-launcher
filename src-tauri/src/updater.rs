//! Kubiq updates itself: on start (release builds) the UI asks check_update(); if
//! https://kubiq-launcher.pages.dev/updates/latest.json lists a newer version, a banner offers
//! install_update(), which downloads the installer, checks its signature against the public
//! key in tauri.conf.json (an update signed with any other key is refused), installs it and
//! restarts Kubiq. Publishing: scripts/release.ps1.

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
}

/// Anonymous launcher counter. The update check also says "this is my first check today / this
/// month / ever", and the website adds 1 to that day's number. No id is sent or stored, so
/// launchers can be counted but never told apart. The only thing kept on this PC is the date
/// of the last counted check (this file in the data folder).
const COUNT_FILE: &str = "last-counted.txt";
/// Always sent, even when there is nothing to count: without it the website thinks it's
/// talking to a launcher from before 0.14.1.
const COUNT_HEADER: &str = "X-Kubiq-Count";

/// Days since 1970 → "2026-12-19" (UTC, like the website counts).
fn date_of(days: i64) -> String {
    // Howard Hinnant's civil_from_days: years start in March, so the leap day comes last.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// What this check counts as, compared with the date of the last counted one.
fn count_as(last: Option<&str>, today: &str) -> &'static str {
    match last {
        None => "day,month,new",
        Some(l) if l == today => "none",
        Some(l) if l.get(..7) == today.get(..7) => "day",
        Some(_) => "day,month",
    }
}

/// None = Kubiq is up to date (or the update server isn't reachable: never an error popup
/// for that, Kubiq must also work offline).
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let today = date_of((secs / 86_400) as i64);
    let file = crate::paths::data_dir(&app)?.join(COUNT_FILE);
    let last = std::fs::read_to_string(&file).ok();
    // Dev builds are us, not players.
    let count = if cfg!(debug_assertions) { "none" } else { count_as(last.as_deref().map(str::trim), &today) };
    let updater = app.updater_builder().header(COUNT_HEADER, count).and_then(|b| b.build()).map_err(|e| e.to_string())?;
    let result = updater.check().await;
    if result.is_ok() && count != "none" {
        // Only after the server answered: offline starts are counted with the next check.
        let _ = std::fs::write(&file, &today);
    }
    Ok(match result {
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
    let updater = app.updater_builder().header(COUNT_HEADER, "none").and_then(|b| b.build()).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::{count_as, date_of};

    #[test]
    fn dates() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(19_782), "2024-02-29");
        assert_eq!(date_of(20_806), "2026-12-19");
        assert_eq!(date_of(20_819), "2027-01-01");
    }

    #[test]
    fn counts_once_per_day_and_month() {
        assert_eq!(count_as(None, "2026-12-19"), "day,month,new");
        assert_eq!(count_as(Some("2026-12-19"), "2026-12-19"), "none");
        assert_eq!(count_as(Some("2026-12-18"), "2026-12-19"), "day");
        assert_eq!(count_as(Some("2026-11-30"), "2026-12-01"), "day,month");
        assert_eq!(count_as(Some("2025-12-19"), "2026-12-19"), "day,month");
    }
}
