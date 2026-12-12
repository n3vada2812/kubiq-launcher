//! Storage overview: what takes how much space in Kubiq's data folder, per instance and for
//! the shared parts (game files, Java, backups). Only reads sizes; the one cleanup it offers
//! (old game logs) touches nothing the player made.

use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// Stable key the UI translates ("mods", "worlds", "java", ...).
    pub key: &'static str,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceStorage {
    pub id: String,
    pub name: String,
    pub size: u64,
    /// Biggest first; parts of 0 bytes are left out.
    pub parts: Vec<Part>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub total: u64,
    pub shared: Vec<Part>,
    /// Biggest first.
    pub instances: Vec<InstanceStorage>,
}

/// Size of a folder (or file) in bytes. Links are not followed: they could point anywhere or loop.
pub fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries.flatten().map(|e| size_of(&e.path())).sum()
}

/// Folders inside an instance's game folder that get their own line; everything else is "other".
const GAME_PARTS: [(&str, &[&str]); 6] = [
    ("mods", &["mods"]),
    ("worlds", &["saves"]),
    ("resourcepacks", &["resourcepacks"]),
    ("shaderpacks", &["shaderpacks"]),
    ("screenshots", &["screenshots"]),
    ("logs", &["logs", "crash-reports"]),
];

fn instance_parts(dir: &Path) -> (u64, Vec<Part>) {
    let total = size_of(dir);
    let game = dir.join("minecraft");
    let mut parts: Vec<Part> = GAME_PARTS
        .iter()
        .map(|(key, folders)| Part { key, size: folders.iter().map(|f| size_of(&game.join(f))).sum() })
        .collect();
    let known: u64 = parts.iter().map(|p| p.size).sum();
    parts.push(Part { key: "other", size: total.saturating_sub(known) });
    parts.retain(|p| p.size > 0);
    parts.sort_by(|a, b| b.size.cmp(&a.size));
    (total, parts)
}

#[tauri::command]
pub async fn storage_overview(app: AppHandle) -> Result<Overview, String> {
    let data = crate::paths::data_dir(&app)?;
    let instances = crate::instances::list_instances(app.clone())?;
    tauri::async_runtime::spawn_blocking(move || {
        let meta = data.join("meta");
        let java = size_of(&meta.join("java"));
        let mut shared = vec![
            Part { key: "java", size: java },
            Part { key: "gamefiles", size: size_of(&meta).saturating_sub(java) },
            Part { key: "snapshots", size: size_of(&data.join("snapshots")) },
            Part { key: "worldbackups", size: size_of(&data.join("world-backups")) },
            Part { key: "downloads", size: size_of(&data.join("downloads")) },
            Part { key: "skins", size: size_of(&data.join("skin-library")) + size_of(&data.join("skins")) },
        ];
        shared.retain(|p| p.size > 0);
        shared.sort_by(|a, b| b.size.cmp(&a.size));

        let mut list: Vec<InstanceStorage> = instances
            .into_iter()
            .map(|i| {
                let (size, parts) = instance_parts(&data.join("instances").join(&i.id));
                let name = if i.managed { "Kubiq Client".to_string() } else { i.name };
                InstanceStorage { id: i.id, name, size, parts }
            })
            .collect();
        list.sort_by(|a, b| b.size.cmp(&a.size));
        Overview { total: size_of(&data), shared, instances: list }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Deletes old game logs of one instance: the `logs` folder except today's `latest.log`
/// (the game may be writing it). Crash reports stay, they can still explain a crash.
/// Returns the freed bytes.
#[tauri::command]
pub fn clear_instance_logs(app: AppHandle, id: String) -> Result<u64, String> {
    let logs = crate::instances::game_dir(&app, &id)?.join("logs");
    let Ok(entries) = std::fs::read_dir(&logs) else { return Ok(0) };
    let mut freed = 0;
    for e in entries.flatten() {
        let path = e.path();
        if path.is_file() && e.file_name() != "latest.log" {
            let len = size_of(&path);
            if std::fs::remove_file(&path).is_ok() {
                freed += len;
            }
        }
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_add_up() {
        let dir = std::env::temp_dir().join(format!("kubiq-storage-{}", std::process::id()));
        let game = dir.join("minecraft");
        std::fs::create_dir_all(game.join("mods")).unwrap();
        std::fs::create_dir_all(game.join("saves/w")).unwrap();
        std::fs::write(game.join("mods/a.jar"), vec![0u8; 300]).unwrap();
        std::fs::write(game.join("saves/w/level.dat"), vec![0u8; 100]).unwrap();
        std::fs::write(dir.join("instance.json"), vec![0u8; 10]).unwrap();
        let (total, parts) = instance_parts(&dir);
        assert_eq!(total, 410);
        assert_eq!(parts[0].key, "mods");
        assert_eq!(parts.iter().map(|p| p.size).sum::<u64>(), 410);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
