//! Instances = separate Minecraft setups ("My 100-mods pack", "Vanilla 1.21", ...).
//!
//! Each instance is a folder in the app's data directory:
//!
//! ```text
//! %APPDATA%\com.launcher.app\instances\
//! └── my-100-mods-pack\
//!     ├── instance.json   ← name, version, loader (this file)
//!     └── minecraft\      ← game folder (mods, saves, config...) – used from stage 2 on
//! ```

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

/// Which mod loader an instance uses.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
}

impl Loader {
    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Quilt => "Quilt",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    /// Folder name, unique. Made from the display name.
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    /// e.g. "0.16.9" for Fabric. None for vanilla, or "pick the recommended one at first launch".
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Seconds since 1970, used for sorting.
    pub created_at: u64,
    /// None until the instance has been played once. Set when the game window shows.
    pub last_played: Option<u64>,
    /// Total time played in seconds (start of the visible game until it closed).
    #[serde(default)]
    pub playtime_secs: u64,
    /// Number of switched-on mod jars, for the library cards. Counted fresh by
    /// list_instances and never read from instance.json (a stored value would go stale).
    #[serde(default, skip_deserializing)]
    pub mod_count: u32,
    /// Result of the last mod check, saved by compat::check_mods. The library shows it as a
    /// colored stripe on the tile, without having to open 100 jars for every instance again.
    #[serde(default)]
    pub last_check: Option<CheckSummary>,
    /// Filled by list_instances: does the folder contain an own cover picture?
    #[serde(default, skip_deserializing)]
    pub has_cover: bool,
    /// Extra Java arguments for this instance only (e.g. a different garbage collector),
    /// separated by spaces. Empty = Kubiq's defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jvm_args: Option<String>,
    /// Own RAM for this instance in MB (big modpacks need more). None = the value from the settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    /// Run by Kubiq itself (the Kubiq Client): hidden in the library, set up and kept
    /// up to date from the "Kubiq Client" page.
    #[serde(default)]
    pub managed: bool,
    /// Folder in the library ("PvP", "Mit Freunden" …). None = not in a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CheckSummary {
    pub errors: u32,
    pub warnings: u32,
}

/// What the UI sends when the user clicks "Create".
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewInstance {
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    pub loader_version: Option<String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `%APPDATA%\com.launcher.app\instances`, created if missing.
fn instances_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = crate::paths::instances_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| tr!("Konnte {} nicht anlegen: {e}", "Could not create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Only plain folder names are accepted, so the UI can never reach outside instances\.
fn check_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err(tr!("Ungültige Instanz.", "Invalid instance."));
    }
    Ok(())
}

/// Reads one instance's `instance.json`.
pub fn load(app: &AppHandle, id: &str) -> Result<Instance, String> {
    check_id(id)?;
    let file = instances_dir(app)?.join(id).join("instance.json");
    let text = fs::read_to_string(&file).map_err(|_| tr!("Instanz nicht gefunden.", "Instance not found."))?;
    let mut instance: Instance = serde_json::from_str(&text).map_err(|e| tr!("instance.json ist kaputt: {e}", "instance.json is broken: {e}"))?;
    move_old_memory(&mut instance);
    Ok(instance)
}

/// Before RAM per instance existed, Auto-Tune put "-Xmx4096M" into the Java arguments. Read it
/// as the instance's memory, so the RAM field shows it and the settings don't secretly lose.
fn move_old_memory(instance: &mut Instance) {
    let Some(args) = &instance.jvm_args else { return };
    if instance.memory_mb.is_none() {
        instance.memory_mb = args.split_whitespace().rev().find_map(|a| {
            let v = a.strip_prefix("-Xmx")?.to_ascii_uppercase();
            if let Some(m) = v.strip_suffix('M') { m.parse().ok() } else { v.strip_suffix('G')?.parse::<u32>().ok().map(|g| g * 1024) }
        });
    }
    instance.jvm_args = Some(crate::jvmargs::without_memory(args)).filter(|a| !a.is_empty());
}

pub fn save(app: &AppHandle, instance: &Instance) -> Result<(), String> {
    let folder = instances_dir(app)?.join(&instance.id);
    let json = serde_json::to_string_pretty(instance).map_err(|e| e.to_string())?;
    fs::write(folder.join("instance.json"), json).map_err(|e| e.to_string())
}

/// Remembers when an instance was last started (the library sorts by this).
pub fn mark_played(app: &AppHandle, id: &str) {
    if let Ok(mut instance) = load(app, id) {
        instance.last_played = Some(now());
        let _ = save(app, &instance);
    }
}

/// Game closed: adds the time since it showed (last_played) to the total. Capped at 24 h
/// per session, so a wrong system clock can't add years.
pub fn add_playtime(app: &AppHandle, id: &str) {
    if let Ok(mut instance) = load(app, id) {
        if let Some(start) = instance.last_played {
            let secs = now().saturating_sub(start).min(24 * 3600);
            instance.playtime_secs += secs;
            let _ = save(app, &instance);
            crate::stats::record(app, id, start, secs);
        }
    }
}

/// Picks a free folder name for a new instance: my-pack, my-pack-2, my-pack-3, ...
/// (The Kubiq Client folder name is reserved, so a user instance never takes it.)
fn free_id(dir: &std::path::Path, name: &str) -> String {
    let base = slugify(name);
    let mut id = base.clone();
    let mut n = 2;
    while dir.join(&id).exists() || id == crate::kubiq_client::INSTANCE_ID {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Turns "My Cool Pack!" into "my-cool-pack", safe to use as a Windows folder name.
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.trim().to_lowercase().chars() {
        // German umlauts become readable letters instead of vanishing ("Über" → "ueber").
        let replacement = match c {
            'ä' => "ae",
            'ö' => "oe",
            'ü' => "ue",
            'ß' => "ss",
            _ => "",
        };
        if !replacement.is_empty() {
            slug.push_str(replacement);
        } else if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    // Keep folder paths short: Windows has trouble with very long paths deep inside .minecraft.
    let slug: String = slug.chars().take(40).collect();
    let slug = slug.trim_matches('-').to_string();
    // Windows refuses folders with these names (old DOS device names).
    const RESERVED: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
        "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if slug.is_empty() {
        "instance".to_string()
    } else if RESERVED.contains(&slug.as_str()) {
        format!("{slug}-instanz")
    } else {
        slug
    }
}

#[tauri::command]
pub fn list_instances(app: AppHandle) -> Result<Vec<Instance>, String> {
    let dir = instances_dir(&app)?;
    let mut list = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?.path().join("instance.json");
        // Folders without a readable instance.json are skipped instead of crashing the list.
        if let Ok(text) = fs::read_to_string(&file) {
            if let Ok(mut instance) = serde_json::from_str::<Instance>(&text) {
                move_old_memory(&mut instance);
                instance.mod_count = count_mods(&dir.join(&instance.id).join("minecraft").join("mods"));
                instance.has_cover = cover_path(&dir.join(&instance.id)).is_some();
                list.push(instance);
            }
        }
    }
    // Most recently played first, then newest created.
    list.sort_by(|a, b| {
        b.last_played.unwrap_or(0).cmp(&a.last_played.unwrap_or(0))
            .then(b.created_at.cmp(&a.created_at))
    });
    Ok(list)
}

/// Switched-on mods only (".jar"); switched-off ones end in ".jar.disabled". No folder = 0.
fn count_mods(dir: &std::path::Path) -> u32 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".jar"))
                .count() as u32
        })
        .unwrap_or(0)
}

#[tauri::command]
pub fn create_instance(app: AppHandle, new: NewInstance) -> Result<Instance, String> {
    create(&app, new)
}

/// Creates the folder + instance.json. Also used by the modpack and launcher import.
pub fn create(app: &AppHandle, new: NewInstance) -> Result<Instance, String> {
    let name = new.name.trim();
    if name.is_empty() {
        return Err(tr!("Bitte gib einen Namen ein.", "Please enter a name."));
    }
    if new.game_version.trim().is_empty() {
        return Err(tr!("Bitte wähle eine Minecraft-Version.", "Please pick a Minecraft version."));
    }

    let dir = instances_dir(app)?;
    let id = free_id(&dir, name);

    let instance = Instance {
        id: id.clone(),
        name: name.to_string(),
        game_version: new.game_version,
        loader: new.loader,
        loader_version: if new.loader == Loader::Vanilla { None } else { new.loader_version },
        created_at: now(),
        last_played: None,
        playtime_secs: 0,
        mod_count: 0,
        last_check: None,
        has_cover: false,
        jvm_args: None,
        memory_mb: None,
        managed: false,
        group: None,
    };

    let folder = dir.join(&id);
    fs::create_dir_all(folder.join("minecraft").join("mods")).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&instance).map_err(|e| e.to_string())?;
    fs::write(folder.join("instance.json"), json).map_err(|e| e.to_string())?;
    Ok(instance)
}

#[tauri::command]
pub fn delete_instance(
    app: AppHandle,
    running: tauri::State<'_, crate::launch::Running>,
    id: String,
) -> Result<(), String> {
    check_id(&id)?;
    crate::launch::stop_hidden(&app, &id);
    if running.is_running(&id) {
        return Err(tr!("Die Instanz läuft gerade. Bitte erst das Spiel schließen.", "The instance is running. Please close the game first."));
    }
    let folder = instances_dir(&app)?.join(&id);
    if !folder.join("instance.json").exists() {
        return Err(tr!("Instanz nicht gefunden.", "Instance not found."));
    }
    fs::remove_dir_all(&folder).map_err(|e| tr!("Konnte {} nicht löschen: {e}", "Could not delete {}: {e}", folder.display()))?;
    crate::snapshots::delete_all(&app, &id);
    crate::worlds::delete_all(&app, &id);
    Ok(())
}

/// Copies an instance (mods, configs, worlds, resource packs, everything) under a new name,
/// e.g. to try new mods without risking the original. Logs and crash reports stay behind,
/// and the copy starts with no play time and no "last played".
#[tauri::command]
pub async fn duplicate_instance(app: AppHandle, id: String) -> Result<Instance, String> {
    let source = load(&app, &id)?;
    if source.managed {
        return Err(tr!("Der Kubiq Client kann nicht kopiert werden.", "The Kubiq Client can't be copied."));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = instances_dir(&app)?;
        let name = tr!("{} (Kopie)", "{} (copy)", source.name);
        let new_id = free_id(&dir, &name);
        let target = dir.join(&new_id);
        copy_tree(&dir.join(&id), &target).inspect_err(|_| {
            let _ = fs::remove_dir_all(&target); // no half copy left behind
        })?;
        let copy = Instance {
            id: new_id,
            name,
            created_at: now(),
            last_played: None,
            playtime_secs: 0,
            ..source
        };
        save(&app, &copy)?;
        Ok(copy)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Recursive copy without logs, crash reports and Java crash dumps (those can contain tokens).
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_lowercase();
        if lower == "logs" || lower == "crash-reports" || lower.starts_with("hs_err_pid") {
            continue;
        }
        let path = entry.path();
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            copy_tree(&path, &to.join(&name))?;
        } else if ty.is_file() {
            fs::copy(&path, to.join(&name)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        // Links are skipped: they could point anywhere.
    }
    Ok(())
}

/// Switches an instance to the newest recommended loader version (fix for "needs Fabric Loader ≥ x").
/// Kubiq downloads the new loader at the next start.
#[tauri::command]
pub async fn update_loader_version(
    app: AppHandle,
    running: tauri::State<'_, crate::launch::Running>,
    id: String,
) -> Result<Instance, String> {
    let mut instance = load(&app, &id)?;
    if running.is_running(&id) {
        return Err(tr!("Die Instanz läuft gerade. Bitte erst das Spiel schließen.", "The instance is running. Please close the game first."));
    }
    if instance.loader == Loader::Vanilla {
        return Err(tr!("Vanilla hat keinen Mod-Loader.", "Vanilla has no mod loader."));
    }
    instance.loader_version = Some(crate::loaders::default_version(instance.loader, &instance.game_version).await?);
    save(&app, &instance)?;
    Ok(instance)
}

/// Removes a half-imported instance again (import failed or was cancelled).
pub fn discard(app: &AppHandle, id: &str) {
    if check_id(id).is_ok() {
        if let Ok(dir) = instances_dir(app) {
            let _ = fs::remove_dir_all(dir.join(id));
        }
    }
}

/// `instances\<id>\minecraft`, the game folder of an instance.
pub fn game_dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    check_id(id)?;
    Ok(instances_dir(app)?.join(id).join("minecraft"))
}

/// Puts an instance into a library folder (or takes it out with None / an empty name).
#[tauri::command]
pub fn set_instance_group(app: AppHandle, id: String, group: Option<String>) -> Result<(), String> {
    let mut instance = load(&app, &id)?;
    let group = group.map(|g| g.trim().chars().take(40).collect::<String>()).filter(|g| !g.is_empty());
    instance.group = group;
    save(&app, &instance)
}

/// Opens the instance's game folder in Explorer (handy for dropping in mods by hand).
#[tauri::command]
pub fn open_instance_folder(app: AppHandle, id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    check_id(&id)?;
    let folder = instances_dir(&app)?.join(id).join("minecraft");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|e| tr!("Ordner konnte nicht geöffnet werden: {e}", "Could not open the folder: {e}"))
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slugify_makes_safe_folder_names() {
        assert_eq!(slugify("My Cool Pack!"), "my-cool-pack");
        assert_eq!(slugify("  100 Mods  "), "100-mods");
        assert_eq!(slugify("???"), "instance");
        assert_eq!(slugify("../../evil"), "evil");
        assert_eq!(slugify("Über Pack"), "ueber-pack");
        assert_eq!(slugify("CON"), "con-instanz");
        assert_eq!(slugify(&"a".repeat(100)).len(), 40);
    }
}

// ───────────────────────── Cover pictures ─────────────────────────
// An instance can have its own picture instead of the generated block island:
// <instance>/cover.png (or .jpg / .webp). Imported Modrinth modpacks get theirs automatically.

const COVER_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// Big enough for a sharp tile, small enough that the library still loads quickly.
const COVER_MAX_BYTES: u64 = 8 * 1024 * 1024;

pub fn cover_path(folder: &std::path::Path) -> Option<PathBuf> {
    COVER_EXTS.iter().map(|e| folder.join(format!("cover.{e}"))).find(|p| p.is_file())
}

/// Checks the first bytes, so a renamed .exe can never pose as a picture.
fn image_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Replaces the cover with `bytes` (old cover files are removed first).
pub fn store_cover(app: &AppHandle, id: &str, bytes: &[u8]) -> Result<(), String> {
    check_id(id)?;
    let kind = image_kind(bytes).ok_or_else(|| tr!("Das ist kein PNG-, JPG- oder WebP-Bild.", "That is not a PNG, JPG or WebP picture."))?;
    if bytes.len() as u64 > COVER_MAX_BYTES {
        return Err(tr!("Das Bild ist zu groß (höchstens 8 MB).", "The picture is too big (8 MB at most)."));
    }
    let folder = instances_dir(app)?.join(id);
    if !folder.join("instance.json").exists() {
        return Err(tr!("Instanz nicht gefunden.", "Instance not found."));
    }
    while let Some(old) = cover_path(&folder) {
        fs::remove_file(old).map_err(|e| e.to_string())?;
    }
    fs::write(folder.join(format!("cover.{kind}")), bytes).map_err(|e| e.to_string())
}

/// The cover as a data URL for an <img>, or None if the instance has none.
#[tauri::command]
pub fn get_instance_cover(app: AppHandle, id: String) -> Result<Option<String>, String> {
    check_id(&id)?;
    let Some(path) = cover_path(&instances_dir(&app)?.join(&id)) else { return Ok(None) };
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let mime = match image_kind(&bytes) {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => return Ok(None),
    };
    Ok(Some(format!("data:{mime};base64,{}", crate::inspect::base64(&bytes))))
}

/// Lets the user pick a picture (file dialog) and copies it into the instance as its cover.
/// Returns false if the dialog was cancelled. The path never comes from the UI.
#[tauri::command]
pub async fn pick_instance_cover(app: AppHandle, id: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    check_id(&id)?;
    let picked = app
        .dialog()
        .file()
        .set_title("Bild für die Instanz")
        .add_filter("Bilder", &COVER_EXTS)
        .blocking_pick_file();
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(false) };
    let size = fs::metadata(&path).map_err(|_| "Bild nicht gefunden.".to_string())?.len();
    if size > COVER_MAX_BYTES {
        return Err("Das Bild ist zu groß (höchstens 8 MB).".into());
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    store_cover(&app, &id, &bytes)?;
    Ok(true)
}

/// Back to the generated block island.
#[tauri::command]
pub fn remove_instance_cover(app: AppHandle, id: String) -> Result<(), String> {
    check_id(&id)?;
    let folder = instances_dir(&app)?.join(&id);
    while let Some(old) = cover_path(&folder) {
        fs::remove_file(old).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod cover_tests {
    #[test]
    fn recognizes_pictures_by_content() {
        assert_eq!(super::image_kind(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]), Some("png"));
        assert_eq!(super::image_kind(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(super::image_kind(b"RIFF0000WEBPVP8 "), Some("webp"));
        assert_eq!(super::image_kind(b"MZ not a picture"), None);
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    #[test]
    fn old_xmx_becomes_memory() {
        let mut i: Instance = serde_json::from_str(r#"{"id":"a","name":"a","gameVersion":"1.21","loader":"fabric","createdAt":0,"jvmArgs":"-Xmx6G -XX:+UseZGC"}"#).unwrap();
        move_old_memory(&mut i);
        assert_eq!(i.memory_mb, Some(6144));
        assert_eq!(i.jvm_args.as_deref(), Some("-XX:+UseZGC"));
    }
}
