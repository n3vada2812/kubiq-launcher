//! Snapshots ("Zeitmaschine"): a zip of an instance's mods and configs, taken automatically
//! before every risky change (updates, removing mods, crash search) and by hand. Restoring
//! one puts the instance back exactly as it was. Worlds are only included when asked for,
//! because they can be gigabytes big.
//!
//! ```text
//! <data>\snapshots\<instance id>\
//!     index.json            list of snapshots (newest first)
//!     <snapshot id>.zip     the files, paths relative to the game folder
//! ```

use crate::{instances, paths};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use zip::write::SimpleFileOptions;

/// Folders that make up "the modpack". `saves` is added only for snapshots with worlds.
const FOLDERS: [&str; 6] = ["mods", "config", "defaultconfigs", "kubejs", "scripts", "shaderpacks"];
/// Single files next to them (keybindings, video settings, servers).
const FILES: [&str; 3] = ["options.txt", "optionsshaders.txt", "servers.dat"];
/// Automatic snapshots beyond this many are deleted (oldest first). Manual ones are kept.
const KEEP_AUTO: usize = 10;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Milliseconds since 1970; also the zip's file name.
    pub id: u64,
    pub label: String,
    pub auto: bool,
    pub with_worlds: bool,
    pub size: u64,
    pub mod_count: u32,
}

fn dir(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    instances::game_dir(app, instance_id)?; // validates the id (no "..\" tricks)
    Ok(paths::data_dir(app)?.join("snapshots").join(instance_id))
}

fn read_index(dir: &Path) -> Vec<Snapshot> {
    fs::read_to_string(dir.join("index.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_index(dir: &Path, list: &[Snapshot]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(dir.join("index.json"), text).map_err(|e| e.to_string())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Every file to put in the zip, as (path on disk, path inside the zip with "/" separators).
fn collect(game: &Path, with_worlds: bool) -> Vec<(PathBuf, String)> {
    fn walk(base: &Path, path: &Path, out: &mut Vec<(PathBuf, String)>) {
        let Ok(rd) = fs::read_dir(path) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                // Minecraft keeps the world locked while running; the lock file can't be read.
                if rel.file_name().is_some_and(|n| n == "session.lock") {
                    continue;
                }
                out.push((p.clone(), rel.to_string_lossy().replace('\\', "/")));
            }
        }
    }
    let mut out = Vec::new();
    let folders = FOLDERS.iter().copied().chain(with_worlds.then_some("saves"));
    for f in folders {
        walk(game, &game.join(f), &mut out);
    }
    for f in FILES {
        if game.join(f).is_file() {
            out.push((game.join(f), f.to_string()));
        }
    }
    out
}

/// Takes a snapshot. Blocking (zips files): call from spawn_blocking.
pub fn take(app: &AppHandle, instance_id: &str, label: &str, auto: bool, with_worlds: bool) -> Result<Snapshot, String> {
    let game = instances::game_dir(app, instance_id)?;
    let dir = dir(app, instance_id)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let id = now_ms();
    let zip_path = dir.join(format!("{id}.zip"));
    let part = dir.join(format!("{id}.zip.part"));

    let files = collect(&game, with_worlds);
    let mod_count = files
        .iter()
        .filter(|(_, rel)| rel.starts_with("mods/") && rel.ends_with(".jar") && !rel[5..].contains('/'))
        .count() as u32;
    {
        let mut zip = zip::ZipWriter::new(File::create(&part).map_err(|e| e.to_string())?);
        for (path, rel) in &files {
            // Jars and zips are already compressed: storing them is much faster and just as small.
            let packed = rel.ends_with(".jar") || rel.ends_with(".zip") || rel.ends_with(".disabled");
            let method = if packed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            let opts = SimpleFileOptions::default().compression_method(method).large_file(true);
            let Ok(mut src) = File::open(path) else { continue }; // a file that vanished meanwhile
            zip.start_file(rel.as_str(), opts).map_err(|e| e.to_string())?;
            io::copy(&mut src, &mut zip).map_err(|e| format!("{rel}: {e}"))?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    fs::rename(&part, &zip_path).map_err(|e| e.to_string())?;

    let snap = Snapshot {
        id,
        label: label.to_string(),
        auto,
        with_worlds,
        size: fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0),
        mod_count,
    };
    let mut list = read_index(&dir);
    list.insert(0, snap.clone());
    // Keep only the newest automatic ones; never touch the ones made by hand.
    let mut autos = 0;
    list.retain(|s| {
        if !s.auto {
            return true;
        }
        autos += 1;
        if autos > KEEP_AUTO {
            let _ = fs::remove_file(dir.join(format!("{}.zip", s.id)));
            return false;
        }
        true
    });
    write_index(&dir, &list)?;
    Ok(snap)
}

/// Same as `take`, but from async code (the zipping runs on a worker thread).
pub async fn take_async(app: &AppHandle, instance_id: &str, label: &str, with_worlds: bool, auto: bool) -> Result<Snapshot, String> {
    let (app, id, label) = (app.clone(), instance_id.to_string(), label.to_string());
    tauri::async_runtime::spawn_blocking(move || take(&app, &id, &label, auto, with_worlds))
        .await
        .map_err(|e| e.to_string())?
}

/// Puts the instance back to the snapshot. Folders that are in the snapshot's scope are
/// replaced completely (so mods added later disappear again); everything else stays.
fn restore(app: &AppHandle, instance_id: &str, snapshot_id: u64) -> Result<(), String> {
    let game = instances::game_dir(app, instance_id)?;
    let dir = dir(app, instance_id)?;
    let snap = read_index(&dir)
        .into_iter()
        .find(|s| s.id == snapshot_id)
        .ok_or_else(|| tr!("Diesen Snapshot gibt es nicht mehr.", "This snapshot no longer exists."))?;
    let mut zip = zip::ZipArchive::new(File::open(dir.join(format!("{snapshot_id}.zip"))).map_err(|e| e.to_string())?)
        .map_err(|e| tr!("Snapshot ist beschädigt: {e}", "Snapshot is damaged: {e}"))?;

    // Safety net: the current state becomes a snapshot first, so a restore can be undone too.
    take(app, instance_id, "Vor dem Wiederherstellen", true, snap.with_worlds)?;

    let scope = FOLDERS.iter().copied().chain(snap.with_worlds.then_some("saves"));
    for f in scope {
        let p = game.join(f);
        if p.exists() {
            fs::remove_dir_all(&p).map_err(|e| tr!("Konnte {f} nicht leeren: {e}", "Could not empty {f}: {e}"))?;
        }
    }
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        // enclosed_name() refuses "../" paths, so a broken zip can't write outside the folder.
        let Some(rel) = entry.enclosed_name() else { continue };
        let target = game.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        File::create(&target).and_then(|mut f| f.write_all(&buf)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ensure_not_running(app: &AppHandle, id: &str) -> Result<(), String> {
    use tauri::Manager;
    if app.state::<crate::launch::Running>().is_running(id) {
        return Err(tr!("Die Instanz läuft gerade. Bitte erst das Spiel schließen.", "The instance is running. Please close the game first."));
    }
    Ok(())
}

#[tauri::command]
pub fn list_snapshots(app: AppHandle, instance_id: String) -> Result<Vec<Snapshot>, String> {
    Ok(read_index(&dir(&app, &instance_id)?))
}

#[tauri::command]
pub async fn create_snapshot(app: AppHandle, instance_id: String, label: String, with_worlds: bool) -> Result<Snapshot, String> {
    let label = if label.trim().is_empty() { "Von Hand".to_string() } else { label.trim().chars().take(60).collect() };
    take_async(&app, &instance_id, &label, with_worlds, false).await
}

#[tauri::command]
pub async fn restore_snapshot(app: AppHandle, instance_id: String, snapshot_id: u64) -> Result<(), String> {
    ensure_not_running(&app, &instance_id)?;
    let _guard = crate::mods::LOCK.lock().await; // no mod install/update at the same time
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || restore(&app2, &instance_id, snapshot_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_snapshot(app: AppHandle, instance_id: String, snapshot_id: u64) -> Result<(), String> {
    let dir = dir(&app, &instance_id)?;
    let mut list = read_index(&dir);
    list.retain(|s| s.id != snapshot_id);
    let _ = fs::remove_file(dir.join(format!("{snapshot_id}.zip")));
    write_index(&dir, &list)
}

/// Called when an instance is deleted: its snapshots go too.
pub fn delete_all(app: &AppHandle, instance_id: &str) {
    if let Ok(d) = dir(app, instance_id) {
        let _ = fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_mods_and_configs_but_not_worlds_by_default() {
        let tmp = std::env::temp_dir().join(format!("kubiq-snap-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        for p in ["mods/a.jar", "config/x.toml", "saves/World/level.dat", "saves/World/session.lock", "options.txt", "logs/latest.log"] {
            let f = tmp.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, "x").unwrap();
        }
        let mut no_worlds: Vec<String> = collect(&tmp, false).into_iter().map(|(_, r)| r).collect();
        no_worlds.sort();
        assert_eq!(no_worlds, vec!["config/x.toml", "mods/a.jar", "options.txt"]);
        let with: Vec<String> = collect(&tmp, true).into_iter().map(|(_, r)| r).collect();
        assert!(with.contains(&"saves/World/level.dat".to_string()));
        assert!(!with.iter().any(|r| r.ends_with("session.lock")));
        let _ = fs::remove_dir_all(&tmp);
    }
}
