//! Taking over instances from other launchers: Modrinth App, Prism Launcher and CurseForge.
//!
//! We only READ their folders. The import copies the game folder (mods, configs, worlds, …)
//! into a new Kubiq instance, so the original keeps working in the other launcher.
//!
//! Where each launcher keeps its instances (Windows):
//! - Modrinth App: `%APPDATA%\ModrinthApp\profiles\<name>\`, the list with versions is in the
//!   SQLite database `app.db` next to it (older versions: `com.modrinth.theseus`).
//! - Prism Launcher: `%APPDATA%\PrismLauncher\instances\<name>\` with `instance.cfg` (name) and
//!   `mmc-pack.json` (Minecraft + loader), game folder in `minecraft\` or `.minecraft\`.
//! - CurseForge: `%USERPROFILE%\curseforge\minecraft\Instances\<name>\` with `minecraftinstance.json`.

use crate::instances::{self, Instance, Loader, NewInstance};
use crate::mrpack::emit_progress;
use crate::{loaders, mods};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExternalInstance {
    /// "Modrinth App", "Prism Launcher" or "CurseForge"
    pub source: String,
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    pub loader_version: Option<String>,
    /// The game folder (contains mods\, saves\, …)
    pub path: String,
    pub mod_count: usize,
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn count_mods(game_dir: &Path) -> usize {
    std::fs::read_dir(game_dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.ends_with(".jar") || n.ends_with(".jar.disabled")
        })
        .count()
}

fn loader_from_name(name: &str) -> Loader {
    match name.to_lowercase().as_str() {
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        _ => Loader::Vanilla,
    }
}

// ───────────────────────── Modrinth App ─────────────────────────

fn modrinth_app() -> Vec<ExternalInstance> {
    let Some(appdata) = env_dir("APPDATA") else { return Vec::new() };
    let mut out = Vec::new();
    for base in [appdata.join("ModrinthApp"), appdata.join("com.modrinth.theseus")] {
        let db = base.join("app.db");
        if !db.exists() {
            continue;
        }
        // The Modrinth App may be running and writing to its database. So we copy the files
        // (database + write-ahead log) to a temp folder and read the copy – the original is never touched.
        let tmp = std::env::temp_dir().join(format!("kubiq-import-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::copy(base.join(format!("app.db{ext}")), tmp.join(format!("app.db{ext}")));
        }
        let rows = read_modrinth_db(&tmp.join("app.db"));
        let _ = std::fs::remove_dir_all(&tmp);
        for (path, name, game, loader, loader_version) in rows {
            let dir = base.join("profiles").join(&path);
            if !dir.is_dir() {
                continue;
            }
            out.push(ExternalInstance {
                source: "Modrinth App".into(),
                name,
                game_version: game,
                loader: loader_from_name(&loader),
                loader_version,
                mod_count: count_mods(&dir),
                path: dir.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

type Row = (String, String, String, String, Option<String>);

fn read_modrinth_db(db: &Path) -> Vec<Row> {
    let Ok(conn) = rusqlite::Connection::open(db) else { return Vec::new() };
    // Newer Modrinth App (2025+): versions live in "content sets".
    let new_schema = "SELECT i.path, i.name, s.game_version, s.loader, s.loader_version
                      FROM instances i JOIN instance_content_sets s ON s.id = i.applied_content_set_id";
    // Older versions: one "profiles" table.
    let old_schema = "SELECT path, name, game_version, mod_loader, mod_loader_version FROM profiles";
    for sql in [new_schema, old_schema] {
        let Ok(mut stmt) = conn.prepare(sql) else { continue };
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)));
        if let Ok(rows) = rows {
            return rows.flatten().collect();
        }
    }
    Vec::new()
}

// ───────────────────────── Prism Launcher ─────────────────────────

#[derive(Deserialize)]
struct MmcPack {
    components: Vec<MmcComponent>,
}

#[derive(Deserialize)]
struct MmcComponent {
    uid: String,
    version: Option<String>,
}

fn cfg_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string()))
}

fn prism() -> Vec<ExternalInstance> {
    let Some(appdata) = env_dir("APPDATA") else { return Vec::new() };
    let mut out = Vec::new();
    for (root, label) in [(appdata.join("PrismLauncher"), "Prism Launcher"), (appdata.join("MultiMC"), "MultiMC")] {
        // Prism lets you move the instance folder; the setting is in prismlauncher.cfg.
        let cfg = std::fs::read_to_string(root.join("prismlauncher.cfg")).unwrap_or_default();
        let dir = match cfg_value(&cfg, "InstanceDir") {
            Some(d) if Path::new(&d).is_absolute() => PathBuf::from(d),
            Some(d) if !d.is_empty() => root.join(d),
            _ => root.join("instances"),
        };
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let inst = entry.path();
            let Ok(pack) = std::fs::read_to_string(inst.join("mmc-pack.json")) else { continue };
            let Ok(pack) = serde_json::from_str::<MmcPack>(&pack) else { continue };
            let cfg = std::fs::read_to_string(inst.join("instance.cfg")).unwrap_or_default();
            let version = |uid: &str| pack.components.iter().find(|c| c.uid == uid).and_then(|c| c.version.clone());
            let Some(game) = version("net.minecraft") else { continue };
            let (loader, loader_version) = [
                ("net.fabricmc.fabric-loader", Loader::Fabric),
                ("org.quiltmc.quilt-loader", Loader::Quilt),
                ("net.neoforged", Loader::NeoForge),
                ("net.minecraftforge", Loader::Forge),
            ]
            .into_iter()
            .find_map(|(uid, l)| pack.components.iter().any(|c| c.uid == uid).then(|| (l, version(uid))))
            .unwrap_or((Loader::Vanilla, None));
            let game_dir = [inst.join("minecraft"), inst.join(".minecraft")].into_iter().find(|d| d.is_dir());
            let Some(game_dir) = game_dir else { continue };
            out.push(ExternalInstance {
                source: label.into(),
                name: cfg_value(&cfg, "name").unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned()),
                game_version: game,
                loader,
                loader_version,
                mod_count: count_mods(&game_dir),
                path: game_dir.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

// ───────────────────────── CurseForge ─────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfInstance {
    name: String,
    game_version: String,
    base_mod_loader: Option<CfLoader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLoader {
    /// e.g. "forge-47.2.0", "fabric-0.15.11-1.20.1", "neoforge-21.1.77"
    name: String,
    forge_version: Option<String>,
}

fn curseforge() -> Vec<ExternalInstance> {
    let Some(home) = env_dir("USERPROFILE") else { return Vec::new() };
    let mut out = Vec::new();
    for dir in [home.join("curseforge").join("minecraft").join("Instances"), home.join("Documents").join("Curse").join("Minecraft").join("Instances")] {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let inst = entry.path();
            let Ok(text) = std::fs::read_to_string(inst.join("minecraftinstance.json")) else { continue };
            let Ok(cf) = serde_json::from_str::<CfInstance>(&text) else { continue };
            let (loader, loader_version) = match &cf.base_mod_loader {
                Some(l) => {
                    let kind = l.name.split('-').next().unwrap_or("");
                    let version = l.forge_version.clone().or_else(|| l.name.split('-').nth(1).map(String::from));
                    (loader_from_name(kind), version)
                }
                None => (Loader::Vanilla, None),
            };
            out.push(ExternalInstance {
                source: "CurseForge".into(),
                name: cf.name,
                game_version: cf.game_version,
                loader,
                loader_version,
                mod_count: count_mods(&inst),
                path: inst.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

// ───────────────────────── Copy ─────────────────────────

/// Folders that are only caches/logs of the other launcher – not worth copying.
const SKIP: [&str; 9] = ["logs", "crash-reports", ".fabric", ".mixin.out", ".cache", "debug", "natives", ".quilt", "downloads"];

fn collect_files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if dir == base && SKIP.contains(&name.as_str()) {
                continue;
            }
            collect_files(&path, base, out);
        } else if dir == base && (name.starts_with("hs_err_pid") || name.starts_with("replay_pid") || name.ends_with(".heapdump")) {
            // Java crash dumps of the other launcher: useless here, and they contain that
            // launcher's login token in plain text. Never copy them.
            continue;
        } else {
            out.push(path);
        }
    }
}

fn all_external() -> Vec<ExternalInstance> {
    let mut list = modrinth_app();
    list.extend(prism());
    list.extend(curseforge());
    list
}

/// Tauri command: all instances Kubiq found in other launchers.
#[tauri::command]
pub async fn list_external_instances() -> Result<Vec<ExternalInstance>, String> {
    tokio::task::spawn_blocking(all_external).await.map_err(|e| e.to_string())
}

/// Tauri command: copies one external instance (identified by its game folder) into Kubiq.
#[tauri::command]
pub async fn import_external_instance(app: AppHandle, path: String) -> Result<Instance, String> {
    // Look it up again instead of trusting what the UI sent, so only real launcher folders are read.
    let ext = tokio::task::spawn_blocking(all_external)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| tr!("Diese Instanz wurde nicht gefunden.", "This instance was not found."))?;
    let mut loader_version = ext.loader_version.clone();
    if ext.loader == Loader::Forge {
        if let Some(v) = &loader_version {
            loader_version = Some(loaders::forge_full_version(&ext.game_version, v).await);
        }
    }
    let instance = instances::create(
        &app,
        NewInstance { name: ext.name.clone(), game_version: ext.game_version.clone(), loader: ext.loader, loader_version },
    )?;

    let result = async {
        let target = instances::game_dir(&app, &instance.id)?;
        let source = PathBuf::from(&ext.path);
        let files = {
            let source = source.clone();
            tokio::task::spawn_blocking(move || {
                let mut files = Vec::new();
                collect_files(&source, &source, &mut files);
                files
            })
            .await
            .map_err(|e| e.to_string())?
        };
        let total = files.len() as u64;
        for (i, file) in files.iter().enumerate() {
            let rel = file.strip_prefix(&source).map_err(|e| e.to_string())?;
            let to = target.join(rel);
            if let Some(parent) = to.parent() {
                tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
            }
            // A file that is locked (the game is running in the other launcher) is skipped.
            let _ = tokio::fs::copy(file, &to).await;
            if i % 50 == 0 || i as u64 + 1 == total {
                emit_progress(&app, &tr!("Kopiere Dateien …", "Copying files …"), i as u64 + 1, total);
            }
        }
        emit_progress(&app, &tr!("Erkenne Mods …", "Identifying mods …"), 0, 0);
        let mods_dir = target.join("mods");
        std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
        let _guard = mods::LOCK.lock().await;
        let _ = mods::identify(&mods_dir).await;
        Ok::<(), String>(())
    }
    .await;
    match result {
        Ok(()) => Ok(instance),
        Err(e) => {
            instances::discard(&app, &instance.id);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_prism_cfg_and_loader_names() {
        assert_eq!(cfg_value("InstanceType=OneSix\nname=My Pack\n", "name").as_deref(), Some("My Pack"));
        assert_eq!(loader_from_name("NeoForge"), Loader::NeoForge);
        assert_eq!(loader_from_name("minecraft"), Loader::Vanilla);
    }
}

#[cfg(test)]
mod local_check {
    /// Manual check on a real PC: `cargo test lists_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn lists_real_instances() {
        for i in super::all_external() {
            println!("{:?}", i);
        }
    }
}
