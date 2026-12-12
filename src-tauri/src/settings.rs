//! Launcher settings, saved as `settings.json` in the app data folder.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Name for the offline test account (dev builds only, until Microsoft login exists).
    pub player_name: String,
    /// How much RAM Minecraft may use, in MB (Java's -Xmx).
    pub memory_mb: u32,
    /// "calm" = short, quiet transitions (default), "off" = nothing moves.
    /// Spinners and progress bars always move: they show that something is happening.
    pub motion: String,
    /// "dark" (default) or "light". (0.5.0 to 0.9.1 also had "glass" and "glass-light".)
    pub theme: String,
    /// Settings format of the theme. The glass designs were removed again (owner, 0.9.2):
    /// load() turns "glass" into "dark" and "glass-light" into "light".
    #[serde(default)]
    pub theme_version: u32,
    /// "Schnellstart": keep the Kubiq Client loaded and hidden in the background while Kubiq
    /// is open, so Play shows it instantly. Costs 2–4 GB RAM, so off by default.
    pub fast_start: bool,
    /// Page Kubiq opens on: "client" (default) or "library".
    pub start_page: String,
    /// After the game window opens: "stay" (default) or "minimize" (Kubiq comes back when
    /// the game closes, e.g. to show a crash explanation).
    pub after_launch: String,
    /// Size of the game window in pixels; 0 = Minecraft's default (854 x 480).
    /// Ignored when the game itself is set to fullscreen.
    pub window_width: u32,
    pub window_height: u32,
    /// UI language: "en" (default for everyone) or "de". Older versions saved "auto"
    /// (followed Windows); load() turns that into "en", the owner wanted English for all.
    pub language: String,
    /// "Welten vor dem Spielen sichern": zip every world before a start, at most about once a
    /// day per world, newest 3 automatic backups kept. Off by default (big worlds take disk space).
    pub backup_before_play: bool,
    /// Show "Spielt Kubiq Client" on Discord while a game runs (discord.rs). On by default;
    /// only does anything when Discord runs on this PC.
    pub discord_status: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            player_name: "Spieler".into(),
            memory_mb: 4096,
            motion: "calm".into(),
            theme: "dark".into(),
            theme_version: 2,
            fast_start: false,
            start_page: "client".into(),
            after_launch: "stay".into(),
            window_width: 0,
            window_height: 0,
            language: "en".into(),
            backup_before_play: false,
            discord_status: true,
        }
    }
}

/// Minecraft player names: 3–16 characters, letters, digits and underscore.
pub fn valid_player_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Both 0 (Minecraft decides) or a sane window size.
pub fn valid_window_size(w: u32, h: u32) -> bool {
    (w == 0 && h == 0) || ((640..=7680).contains(&w) && (360..=4320).contains(&h))
}

/// Folder with everything Kubiq stores (instances, Java, game files) and its size in bytes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataInfo {
    pub path: String,
    pub size: u64,
}

fn dir_size(path: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            // Links are not followed: they could point anywhere (or loop).
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[tauri::command]
pub async fn data_info(app: AppHandle) -> Result<DataInfo, String> {
    let dir = crate::paths::data_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || DataInfo { size: dir_size(&dir), path: dir.to_string_lossy().into_owned() })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::paths::data_dir(&app)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| tr!("Ordner konnte nicht geöffnet werden: {e}", "Could not open the folder: {e}"))
}

pub fn load(app: &AppHandle) -> Settings {
    crate::paths::data_dir(app)
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok())
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .map(|mut s| {
            if s.language != "de" {
                s.language = "en".into();
            }
            // Glass designs are gone: their users get the solid design of the same brightness.
            s.theme = if s.theme == "light" || s.theme == "glass-light" { "light".into() } else { "dark".into() };
            s.theme_version = 2;
            s
        })
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    load(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    if !valid_player_name(&settings.player_name) {
        return Err(tr!("Spielername: 3–16 Zeichen, nur Buchstaben, Zahlen und _.", "Player name: 3–16 characters, only letters, digits and _."));
    }
    if !(512..=65536).contains(&settings.memory_mb) {
        return Err(tr!("Arbeitsspeicher muss zwischen 512 und 65536 MB liegen.", "Memory must be between 512 and 65536 MB."));
    }
    if !["off", "calm"].contains(&settings.motion.as_str()) {
        return Err(tr!("Unbekannte Animations-Einstellung.", "Unknown animation setting."));
    }
    if !["dark", "light"].contains(&settings.theme.as_str()) {
        return Err(tr!("Unbekanntes Design.", "Unknown theme."));
    }
    if !["client", "library"].contains(&settings.start_page.as_str()) {
        return Err(tr!("Unbekannte Startseite.", "Unknown start page."));
    }
    if !["stay", "minimize"].contains(&settings.after_launch.as_str()) {
        return Err(tr!("Unbekannte Einstellung für den Spielstart.", "Unknown setting for after launch."));
    }
    if !["en", "de"].contains(&settings.language.as_str()) {
        return Err(tr!("Unbekannte Sprache.", "Unknown language."));
    }
    if !valid_window_size(settings.window_width, settings.window_height) {
        return Err(tr!("Fenstergröße: 640×360 bis 7680×4320, oder beides 0 für Standard.", "Window size: 640×360 to 7680×4320, or both 0 for default."));
    }
    let dir = crate::paths::data_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("settings.json"), json).map_err(|e| e.to_string())?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    #[test]
    fn player_names() {
        assert!(super::valid_player_name("Steve_123"));
        assert!(!super::valid_player_name("ab"));
        assert!(!super::valid_player_name("has space"));
        assert!(!super::valid_player_name("waytoolongname12345"));
    }

    #[test]
    fn window_sizes() {
        assert!(super::valid_window_size(0, 0));
        assert!(super::valid_window_size(1920, 1080));
        assert!(!super::valid_window_size(1920, 0));
        assert!(!super::valid_window_size(100, 100));
    }
}
