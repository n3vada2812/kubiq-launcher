//! Where Kubiq keeps its files.
//!
//! ```text
//! %APPDATA%\app.kubiq.launcher\
//! ├── settings.json
//! ├── instances\<id>\...          ← one folder per instance (see instances.rs)
//! └── meta\                       ← shared by all instances, downloaded once
//!     ├── versions\<id>\<id>.json / <id>.jar
//!     ├── libraries\...           ← Maven-style paths, e.g. org\lwjgl\lwjgl\3.3.3\...
//!     ├── natives\<version>\      ← unpacked .dll files
//!     ├── assets\indexes, objects, log_configs, virtual
//!     └── java\<component>\       ← Java runtimes from Mojang
//! ```

use std::path::PathBuf;
use std::sync::Once;
use tauri::{AppHandle, Manager};

/// Folder names from before the app was called Kubiq (newest first):
/// "app.modara.launcher" (as Modara), "com.launcher.app" (the very first build).
const OLD_FOLDERS: [&str; 2] = ["app.modara.launcher", "com.launcher.app"];

pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| tr!("App-Datenordner nicht gefunden: {e}", "App data folder not found: {e}"))?;
    // One-time move from an old name, so existing instances, worlds and downloads aren't lost.
    // Only when the new folder doesn't exist yet: never mixes or overwrites anything.
    static MIGRATE: Once = Once::new();
    MIGRATE.call_once(|| {
        if dir.exists() {
            return;
        }
        for name in OLD_FOLDERS {
            let old = dir.with_file_name(name);
            if old.is_dir() && std::fs::rename(&old, &dir).is_ok() {
                break;
            }
        }
    });
    Ok(dir)
}

pub fn meta_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("meta"))
}

pub fn instances_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("instances"))
}
