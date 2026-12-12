//! "Manager": the player's own collection across all instances.
//! - Favorites: mods, modpacks, resource packs and crosshair designs (favorites.json).
//! - Skin library: PNG skins kept in <data>\skin-library\ (index skin-library.json), with one
//!   click to put a skin on the Microsoft account (Mojang's skin API, the player's own token).
//! - Crosshair: a design from the launcher is handed to the Kubiq Client as
//!   <client gameDir>\config\kubiq-crosshair.json (the mod applies and deletes it).
//! - Resource packs + shaders: search on Modrinth and install into an instance's resourcepacks /
//!   shaderpacks folder.
//! - Own packs ("Meine Packs"): named lists of favorite mods / resource packs / shaders that can be
//!   put into an instance (or a new one) with one click (collections.json).

use crate::{download, instances, modrinth, paths};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;

// ───────────────────────── Favorites ─────────────────────────

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
    /// "mod", "modpack", "resourcepack", "shader" or "crosshair"
    pub kind: String,
    /// Modrinth project id, or the crosshair design id
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    /// Crosshair designs carry their settings here (same JSON the client reads).
    #[serde(default)]
    pub design: Option<serde_json::Value>,
}

fn favorites_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(paths::data_dir(app)?.join("favorites.json"))
}

fn read_favorites(app: &AppHandle) -> Vec<Favorite> {
    favorites_file(app).ok().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn valid_favorite(f: &Favorite) -> bool {
    ["mod", "modpack", "resourcepack", "shader", "crosshair"].contains(&f.kind.as_str())
        && !f.id.is_empty()
        && f.id.len() <= 64
        && f.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && f.title.len() <= 200
        && f.icon_url.as_deref().is_none_or(|u| u.starts_with("https://"))
        && (f.kind != "crosshair" || f.design.as_ref().is_some_and(|d| crosshair_design(d).is_ok()))
}

#[tauri::command]
pub fn list_favorites(app: AppHandle) -> Vec<Favorite> {
    read_favorites(&app)
}

/// Adds or removes a favorite; returns whether it is a favorite now.
#[tauri::command]
pub fn toggle_favorite(app: AppHandle, favorite: Favorite) -> Result<bool, String> {
    if !valid_favorite(&favorite) {
        return Err(tr!("Ungültiger Favorit.", "Invalid favorite."));
    }
    let mut list = read_favorites(&app);
    let before = list.len();
    list.retain(|f| !(f.kind == favorite.kind && f.id == favorite.id));
    let now = list.len() == before;
    if now {
        list.insert(0, favorite);
    }
    write_json(&favorites_file(&app)?, &list)?;
    Ok(now)
}

// ───────────────────────── Crosshair ─────────────────────────

const STYLES: [&str; 6] = ["cross", "cross_dot", "dot", "circle", "circle_dot", "t"];

/// Checks a design and returns it in the exact form the client mod reads.
fn crosshair_design(d: &serde_json::Value) -> Result<serde_json::Value, String> {
    let style = d["style"].as_str().filter(|s| STYLES.contains(s)).ok_or_else(|| tr!("Unbekannte Fadenkreuz-Form.", "Unknown crosshair shape."))?;
    let num = |k: &str, lo: f64, hi: f64| d[k].as_f64().filter(|v| (lo..=hi).contains(v)).ok_or(tr!("Fadenkreuz: {k} ungültig.", "Crosshair: {k} invalid."));
    let color = d["color"].as_str().filter(|c| c.len() == 9 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit())).ok_or_else(|| tr!("Fadenkreuz: Farbe ungültig.", "Crosshair: invalid color."))?;
    Ok(serde_json::json!({
        "style": style,
        "size": num("size", 1.0, 20.0)?,
        "gap": num("gap", 0.0, 10.0)?,
        "thickness": num("thickness", 1.0, 4.0)?,
        "color": color,
        "outline": d["outline"].as_bool().unwrap_or(true),
    }))
}

/// Hands a crosshair design to the Kubiq Client (applied within a second if it's running,
/// otherwise on its next start).
#[tauri::command]
pub fn apply_crosshair(app: AppHandle, design: serde_json::Value) -> Result<(), String> {
    let design = crosshair_design(&design)?;
    let file = instances::game_dir(&app, crate::kubiq_client::INSTANCE_ID)?.join("config").join("kubiq-crosshair.json");
    write_json(&file, &design)
}

// ───────────────────────── Skin library ─────────────────────────

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SkinEntry {
    /// First 16 hex characters of the PNG's SHA-1 (same picture = same entry).
    pub id: String,
    pub name: String,
    /// "classic" (4 px arms) or "slim" (3 px arms)
    pub variant: String,
    pub favorite: bool,
    pub added: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skin {
    #[serde(flatten)]
    pub entry: SkinEntry,
    /// data:image/png;base64,…
    pub image: String,
}

fn skin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(paths::data_dir(app)?.join("skin-library"))
}

fn read_skins(app: &AppHandle) -> Vec<SkinEntry> {
    skin_dir(app).ok().and_then(|d| fs::read_to_string(d.join("skins.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_skins(app: &AppHandle, list: &[SkinEntry]) -> Result<(), String> {
    write_json(&skin_dir(app)?.join("skins.json"), &list)
}

fn check_skin_id(id: &str) -> Result<(), String> {
    if id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()) { Ok(()) } else { Err(tr!("Ungültige Skin-ID.", "Invalid skin id.")) }
}

/// A Minecraft skin: PNG, 64×64 (or the old 64×32), at most 256 KB.
fn valid_skin_png(bytes: &[u8]) -> bool {
    if bytes.len() > 256 * 1024 || bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return false;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    w == 64 && (h == 64 || h == 32)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn add_skin(app: &AppHandle, bytes: &[u8], name: &str, variant: &str) -> Result<SkinEntry, String> {
    if !valid_skin_png(bytes) {
        return Err(tr!("Das ist kein Minecraft-Skin (PNG mit 64×64 Pixeln).", "That is not a Minecraft skin (PNG with 64×64 pixels)."));
    }
    let id = download::sha1_hex(bytes)[..16].to_string();
    let dir = skin_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("{id}.png")), bytes).map_err(|e| e.to_string())?;
    let mut list = read_skins(app);
    if let Some(existing) = list.iter().find(|s| s.id == id) {
        return Ok(existing.clone());
    }
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let entry = SkinEntry { id, name: if name.trim().is_empty() { "Skin".into() } else { name }, variant: variant.into(), favorite: false, added: now_ms() };
    list.insert(0, entry.clone());
    write_skins(app, &list)?;
    Ok(entry)
}

#[tauri::command]
pub async fn list_skins(app: AppHandle) -> Result<Vec<Skin>, String> {
    let dir = skin_dir(&app)?;
    Ok(read_skins(&app)
        .into_iter()
        .filter_map(|e| {
            let bytes = fs::read(dir.join(format!("{}.png", e.id))).ok()?;
            Some(Skin { image: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)), entry: e })
        })
        .collect())
}

/// File dialog: adds one or more skin PNGs to the library. Returns how many were added.
#[tauri::command]
pub async fn import_skins(app: AppHandle) -> Result<usize, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(files) = app.dialog().file().set_title(tr!("Skins hinzufügen", "Add skins")).add_filter("Skin", &["png"]).blocking_pick_files() else { return Ok(0) };
    let mut added = 0;
    for f in files {
        let Ok(path) = f.into_path() else { continue };
        let Ok(bytes) = fs::read(&path) else { continue };
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if add_skin(&app, &bytes, &name, "classic").is_ok() {
            added += 1;
        }
    }
    if added == 0 {
        return Err(tr!("Keine gültige Skin-Datei dabei (PNG mit 64×64 Pixeln).", "No valid skin file in there (PNG with 64×64 pixels)."));
    }
    Ok(added)
}

/// Saves the skin the account wears right now into the library.
#[tauri::command]
pub async fn save_current_skin(app: AppHandle) -> Result<SkinEntry, String> {
    let account = crate::auth::load_account(&app).ok_or("Nicht angemeldet.")?;
    let data = crate::skin::get_skin(app.clone(), account.uuid.clone()).await?.ok_or_else(|| tr!("Du trägst gerade einen Standard-Skin.", "You are wearing a default skin right now."))?;
    let b64 = data.split_once(',').map(|(_, b)| b).ok_or("Skin unlesbar.")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    add_skin(&app, &bytes, &format!("{} (aktuell)", account.name), "classic")
}

#[tauri::command]
pub fn update_skin(app: AppHandle, id: String, name: Option<String>, variant: Option<String>, favorite: Option<bool>) -> Result<(), String> {
    check_skin_id(&id)?;
    let mut list = read_skins(&app);
    let s = list.iter_mut().find(|s| s.id == id).ok_or_else(|| tr!("Skin nicht gefunden.", "Skin not found."))?;
    if let Some(n) = name {
        let n: String = n.chars().filter(|c| !c.is_control()).take(40).collect();
        if !n.trim().is_empty() {
            s.name = n;
        }
    }
    if let Some(v) = variant {
        if v != "classic" && v != "slim" {
            return Err(tr!("Unbekannte Skin-Form.", "Unknown skin model."));
        }
        s.variant = v;
    }
    if let Some(f) = favorite {
        s.favorite = f;
    }
    write_skins(&app, &list)
}

#[tauri::command]
pub fn delete_skin(app: AppHandle, id: String) -> Result<(), String> {
    check_skin_id(&id)?;
    let mut list = read_skins(&app);
    list.retain(|s| s.id != id);
    write_skins(&app, &list)?;
    let _ = fs::remove_file(skin_dir(&app)?.join(format!("{id}.png")));
    Ok(())
}

/// Puts a library skin on the Microsoft account (Mojang's official skin upload). The token
/// is the player's own, fetched fresh from the refresh token in the Credential Manager.
#[tauri::command]
pub async fn apply_skin(app: AppHandle, id: String) -> Result<(), String> {
    check_skin_id(&id)?;
    let entry = read_skins(&app).into_iter().find(|s| s.id == id).ok_or_else(|| tr!("Skin nicht gefunden.", "Skin not found."))?;
    let bytes = fs::read(skin_dir(&app)?.join(format!("{id}.png"))).map_err(|e| e.to_string())?;
    if !valid_skin_png(&bytes) {
        return Err(tr!("Skin-Datei ist beschädigt.", "Skin file is damaged."));
    }
    let account = crate::auth::game_account(&app).await?;
    // multipart/form-data by hand (two fields), so no extra crate is needed.
    let boundary = format!("kubiq{}", &download::sha1_hex(&bytes)[..20]);
    let mut body = Vec::new();
    body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{}\r\n", entry.variant).as_bytes());
    body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
    body.extend(&bytes);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let res = download::client()
        .post("https://api.minecraftservices.com/minecraft/profile/skins")
        .bearer_auth(&account.access_token)
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .await
        .map_err(|e| download::net_error(&e))?;
    if !res.status().is_success() {
        let code = res.status();
        return Err(match code.as_u16() {
            401 | 403 => tr!("Mojang hat das Ändern abgelehnt (Anmeldung abgelaufen?). Melde dich neu an.", "Mojang refused the change (sign-in expired?). Sign in again."),
            429 => tr!("Zu viele Skin-Wechsel kurz hintereinander. Warte eine Minute.", "Too many skin changes in a short time. Wait a minute."),
            _ => tr!("Mojang-Fehler {code}", "Mojang error {code}"),
        });
    }
    Ok(())
}

// ───────────────────────── Resource packs + shaders ─────────────────────────

/// "resourcepack" → resourcepacks/, "shader" → shaderpacks/ (Iris/OptiFine read them there).
fn content_folder(kind: &str) -> Result<&'static str, String> {
    match kind {
        "resourcepack" => Ok("resourcepacks"),
        "shader" => Ok("shaderpacks"),
        _ => Err(tr!("Unbekannte Art.", "Unknown kind.")),
    }
}

/// Resource pack or shader search on Modrinth; game version optional.
#[tauri::command]
pub async fn search_content(kind: String, query: String, game_version: Option<String>, sort: String, offset: u32) -> Result<modrinth::SearchResult, String> {
    content_folder(&kind)?;
    let mut facets = vec![vec![format!("project_type:{kind}")]];
    if let Some(g) = game_version.filter(|g| !g.is_empty()) {
        facets.push(vec![format!("versions:{g}")]);
    }
    let facets = serde_json::to_string(&facets).map_err(|e| e.to_string())?;
    let index = match sort.as_str() {
        "downloads" | "newest" | "updated" | "follows" => sort.as_str(),
        _ => "relevance",
    };
    let url = reqwest::Url::parse_with_params(
        "https://api.modrinth.com/v2/search",
        &[("query", query.as_str()), ("facets", &facets), ("index", index), ("limit", "20"), ("offset", &offset.to_string())],
    )
    .map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await.map_err(|e| tr!("Modrinth-Suche fehlgeschlagen: {e}", "Modrinth search failed: {e}"))
}

/// Downloads a resource pack / shader into the instance's folder for it. version_id = the one
/// the player picked; otherwise the newest release for the instance's Minecraft version.
/// Returns the file name. (Switching it on happens in Minecraft's options.)
#[tauri::command]
pub async fn install_content(app: AppHandle, kind: String, instance_id: String, project_id: String, version_id: Option<String>) -> Result<String, String> {
    let folder = content_folder(&kind)?;
    let instance = instances::load(&app, &instance_id)?;
    let version = match version_id {
        Some(v) => modrinth::version(&v).await?,
        None => {
            let list = modrinth::project_versions(project_id.clone()).await?;
            let fits: Vec<_> = list.iter().filter(|v| v.game_versions.contains(&instance.game_version)).collect();
            let pick = fits.iter().find(|v| v.version_type == "release").or(fits.first()).ok_or(tr!("Dieses Paket gibt es nicht für Minecraft {}.", "This pack is not available for Minecraft {}.", instance.game_version))?;
            modrinth::version(&pick.id).await?
        }
    };
    if version.project_id != project_id {
        return Err(tr!("Version gehört zu einem anderen Projekt.", "Version belongs to another project."));
    }
    let file = version.primary_file().ok_or_else(|| tr!("Keine Datei in dieser Version.", "No file in this version."))?.clone();
    if !file.url.starts_with("https://cdn.modrinth.com/") {
        return Err("Unerwartete Download-Adresse.".into());
    }
    // Only a plain file name, never a path.
    let name = file.filename.replace(['/', '\\', ':'], "_");
    if name.starts_with('.') || !name.to_lowercase().ends_with(".zip") {
        return Err("Unerwarteter Dateiname.".into());
    }
    let path = instances::game_dir(&app, &instance_id)?.join(folder).join(&name);
    download::fetch(&download::Job { url: file.url, path, sha1: Some(file.hashes.sha1), size: Some(file.size) }).await?;
    Ok(name)
}

// ───────────────────────── Sharing ─────────────────────────
// Share codes are built and read in the UI (share.ts). They only carry Modrinth ids; names and
// icons are looked up again here, so a code stays short and can't smuggle in foreign URLs.

#[derive(Serialize, Deserialize)]
pub struct ProjectInfo {
    pub id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub project_type: String,
}

/// Names + icons for up to 300 Modrinth project ids in one request.
#[tauri::command]
pub async fn projects_info(ids: Vec<String>) -> Result<Vec<ProjectInfo>, String> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    if ids.len() > 300 || !ids.iter().all(|i| !i.is_empty() && i.len() <= 64 && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
        return Err(tr!("Ungültige Projekt-IDs.", "Invalid project ids."));
    }
    let list = serde_json::to_string(&ids).map_err(|e| e.to_string())?;
    let url = reqwest::Url::parse_with_params("https://api.modrinth.com/v2/projects", &[("ids", list.as_str())]).map_err(|e| e.to_string())?;
    let mut out: Vec<ProjectInfo> = download::get_json(url.as_str()).await.map_err(|e| format!("Modrinth: {e}"))?;
    for p in &mut out {
        p.icon_url = p.icon_url.take().filter(|u| u.starts_with("https://"));
    }
    Ok(out)
}

/// A skin from a share code (PNG as base64) into the library.
#[tauri::command]
pub fn import_skin_data(app: AppHandle, data: String, name: String, variant: String) -> Result<SkinEntry, String> {
    if variant != "classic" && variant != "slim" {
        return Err(tr!("Unbekannte Skin-Form.", "Unknown skin model."));
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).map_err(|_| tr!("Code ist beschädigt.", "Code is damaged."))?;
    add_skin(&app, &bytes, &name, &variant)
}

/// "Save as" for a library skin (to send it to a friend as a file). None = cancelled.
#[tauri::command]
pub async fn save_skin_file(app: AppHandle, id: String) -> Result<Option<String>, String> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    check_skin_id(&id)?;
    let entry = read_skins(&app).into_iter().find(|s| s.id == id).ok_or_else(|| tr!("Skin nicht gefunden.", "Skin not found."))?;
    let bytes = fs::read(skin_dir(&app)?.join(format!("{id}.png"))).map_err(|e| e.to_string())?;
    let safe: String = entry.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    let mut dialog = app.dialog().file().set_title("Skin speichern").set_file_name(format!("{}.png", safe.trim())).add_filter("Skin", &["png"]);
    if let Ok(desktop) = app.path().desktop_dir() {
        dialog = dialog.set_directory(desktop);
    }
    let Some(dest) = dialog.blocking_save_file() else { return Ok(None) };
    let mut dest = dest.into_path().map_err(|e| e.to_string())?;
    if dest.extension().is_none_or(|e| e != "png") {
        dest.set_extension("png");
    }
    fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

// ───────────────────────── Own packs ─────────────────────────

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    /// Empty when saving a new pack: Rust gives it one.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Favorites of kind mod / resourcepack / shader (no modpacks or crosshairs).
    pub items: Vec<Favorite>,
}

fn collections_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(paths::data_dir(app)?.join("collections.json"))
}

fn read_collections(app: &AppHandle) -> Vec<Collection> {
    collections_file(app).ok().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

#[tauri::command]
pub fn list_collections(app: AppHandle) -> Vec<Collection> {
    read_collections(&app)
}

/// Creates (empty id) or replaces a pack; returns it with its id.
#[tauri::command]
pub fn save_collection(app: AppHandle, mut collection: Collection) -> Result<Collection, String> {
    collection.name = collection.name.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
    if collection.name.is_empty() {
        return Err("Gib dem Pack einen Namen.".into());
    }
    if collection.items.len() > 500 || !collection.items.iter().all(|f| ["mod", "resourcepack", "shader"].contains(&f.kind.as_str()) && valid_favorite(f)) {
        return Err(tr!("Ungültiger Inhalt.", "Invalid content."));
    }
    let mut list = read_collections(&app);
    if collection.id.is_empty() {
        collection.id = download::sha1_hex(format!("{}{}", collection.name, now_ms()).as_bytes())[..12].to_string();
        list.insert(0, collection.clone());
    } else {
        let slot = list.iter_mut().find(|c| c.id == collection.id).ok_or_else(|| tr!("Pack nicht gefunden.", "Pack not found."))?;
        *slot = collection.clone();
    }
    write_json(&collections_file(&app)?, &list)?;
    Ok(collection)
}

#[tauri::command]
pub fn delete_collection(app: AppHandle, id: String) -> Result<(), String> {
    let mut list = read_collections(&app);
    list.retain(|c| c.id != id);
    write_json(&collections_file(&app)?, &list)
}

#[cfg(test)]
mod live_tests {
    /// Talks to the real Modrinth API: cargo test -- --ignored
    #[test]
    #[ignore]
    fn projects_info_reads_names() {
        tauri::async_runtime::block_on(async {
            let list = super::projects_info(vec!["AANobbMI".into(), "P7dR8mSH".into()]).await.unwrap();
            assert_eq!(list.len(), 2);
            assert!(list.iter().any(|p| p.title == "Sodium"));
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn crosshair_designs_are_checked() {
        let ok = serde_json::json!({"style":"cross","size":5,"gap":2,"thickness":1,"color":"#FFFFFFFF","outline":true});
        assert!(super::crosshair_design(&ok).is_ok());
        let bad = serde_json::json!({"style":"cross","size":500,"gap":2,"thickness":1,"color":"#FFFFFFFF"});
        assert!(super::crosshair_design(&bad).is_err());
        let bad_color = serde_json::json!({"style":"dot","size":5,"gap":2,"thickness":1,"color":"red"});
        assert!(super::crosshair_design(&bad_color).is_err());
    }

    #[test]
    fn skin_png_check() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(64u32.to_be_bytes());
        png.extend(64u32.to_be_bytes());
        assert!(super::valid_skin_png(&png));
        let mut big = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        big.extend(128u32.to_be_bytes());
        big.extend(128u32.to_be_bytes());
        assert!(!super::valid_skin_png(&big));
    }
}
