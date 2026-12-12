//! Screenshot gallery of an instance (tab "Screenshots"): the PNGs Minecraft writes into
//! `minecraft/screenshots` when you press F2. The list is cheap (names, dates, sizes); the
//! pictures themselves are loaded one by one as data URLs when the gallery shows them, so a
//! folder with 500 screenshots doesn't freeze anything.

use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    /// File name inside screenshots\ (also the id for get_screenshot).
    pub file: String,
    /// Seconds since 1970 (file time).
    pub taken: u64,
    pub size: u64,
    /// Full path, for "show in folder".
    pub path: String,
}

fn shots_dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    Ok(crate::instances::game_dir(app, id)?.join("screenshots"))
}

/// Only plain file names of pictures, so the UI can never reach outside screenshots\.
fn check_file(file: &str) -> Result<(), String> {
    let lower = file.to_lowercase();
    if file.contains(['/', '\\']) || file.contains("..") || !(lower.ends_with(".png") || lower.ends_with(".jpg")) {
        return Err(tr!("Ungültiger Dateiname.", "Invalid file name."));
    }
    Ok(())
}

/// Newest first. No folder yet = empty list.
#[tauri::command]
pub fn list_screenshots(app: AppHandle, instance_id: String) -> Result<Vec<Shot>, String> {
    let dir = shots_dir(&app, &instance_id)?;
    let mut list: Vec<Shot> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            check_file(&file).ok()?;
            let meta = e.metadata().ok()?;
            let taken = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(Shot { path: e.path().to_string_lossy().into_owned(), file, taken, size: meta.len() })
        })
        .collect();
    list.sort_by(|a, b| b.taken.cmp(&a.taken));
    Ok(list)
}

/// One screenshot as data URL.
#[tauri::command]
pub async fn get_screenshot(app: AppHandle, instance_id: String, file: String) -> Result<String, String> {
    check_file(&file)?;
    let path = shots_dir(&app, &instance_id)?.join(&file);
    let bytes = tauri::async_runtime::spawn_blocking(move || fs::read(path)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let mime = if file.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok(format!("data:{mime};base64,{}", crate::inspect::base64(&bytes)))
}

/// "Als Titelbild": the screenshot becomes the instance's cover picture.
#[tauri::command]
pub fn screenshot_as_cover(app: AppHandle, instance_id: String, file: String) -> Result<(), String> {
    check_file(&file)?;
    let bytes = fs::read(shots_dir(&app, &instance_id)?.join(&file)).map_err(|e| e.to_string())?;
    crate::instances::store_cover(&app, &instance_id, &bytes)
}

/// Opens one screenshot in the Windows photo viewer. Done here (not with the JS opener) so
/// the UI never gets permission to open arbitrary paths.
#[tauri::command]
pub fn open_screenshot(app: AppHandle, instance_id: String, file: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    check_file(&file)?;
    let path = shots_dir(&app, &instance_id)?.join(&file);
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Opens the screenshots folder in Explorer (created if missing).
#[tauri::command]
pub fn open_screenshots_folder(app: AppHandle, instance_id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = shots_dir(&app, &instance_id)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| tr!("Ordner konnte nicht geöffnet werden: {e}", "Could not open the folder: {e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_picture_names() {
        assert!(super::check_file("2026-12-12_10.00.00.png").is_ok());
        assert!(super::check_file("..\\x.png").is_err());
        assert!(super::check_file("a/b.png").is_err());
        assert!(super::check_file("evil.exe").is_err());
    }
}
