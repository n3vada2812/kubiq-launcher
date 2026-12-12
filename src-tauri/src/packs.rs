//! "Shader" and "Texturen" tabs: what lies in an instance's shaderpacks/ and resourcepacks/,
//! which ones are switched on, and switching them.
//!
//! Minecraft itself decides which resource packs are on: options.txt has a line
//! `resourcePacks:["vanilla","file/Faithful.zip"]`. Shaders are Iris's (or Oculus's) business:
//! config/iris.properties (oculus.properties) holds `shaderPack=<file>` + `enableShaders=true`.
//! We only edit those lines, everything else in the files stays as it is. While the game runs
//! it would write its own values back on exit, so the UI only offers switching when it is closed.

use base64::Engine;
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackEntry {
    /// File or folder name inside resourcepacks/ or shaderpacks/.
    pub file: String,
    pub size: u64,
    pub enabled: bool,
    /// From pack.mcmeta (resource packs only), with Minecraft's § color codes removed.
    pub description: Option<String>,
    /// pack.png as data URL (resource packs only).
    pub icon: Option<String>,
    /// Shown above the others: Minecraft draws the list top-first, so the first one wins.
    pub order: Option<usize>,
}

fn folder(kind: &str) -> Result<&'static str, String> {
    match kind {
        "resourcepack" => Ok("resourcepacks"),
        "shader" => Ok("shaderpacks"),
        _ => Err(tr!("Unbekannte Art.", "Unknown kind.")),
    }
}

/// A plain file/folder name from the UI: no paths, so nothing outside the folder can be touched.
fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." || name.contains(':') {
        return Err(tr!("Ungültiger Name.", "Invalid name."));
    }
    Ok(())
}

fn size_of(path: &Path) -> u64 {
    if path.is_dir() {
        fs::read_dir(path).map(|r| r.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
    } else {
        path.metadata().map(|m| m.len()).unwrap_or(0)
    }
}

/// Removes Minecraft's formatting codes ("§a") from pack descriptions.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = false;
        } else if c == '§' {
            skip = true;
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// Description from pack.mcmeta: either a string or a text component (or a list of them).
fn description_of(meta: &serde_json::Value) -> Option<String> {
    fn text(v: &serde_json::Value) -> String {
        match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(a) => a.iter().map(text).collect(),
            serde_json::Value::Object(o) => {
                let mut s = o.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                if let Some(extra) = o.get("extra") {
                    s.push_str(&text(extra));
                }
                s
            }
            _ => String::new(),
        }
    }
    let d = plain(&text(meta.get("pack")?.get("description")?));
    (!d.is_empty()).then(|| d.chars().take(200).collect())
}

/// Reads one file out of a pack (zip or folder), at most 2 MB.
fn read_from_pack(path: &Path, inner: &str) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    if path.is_dir() {
        fs::File::open(path.join(inner)).ok()?.take(2 << 20).read_to_end(&mut buf).ok()?;
    } else {
        let mut zip = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
        zip.by_name(inner).ok()?.take(2 << 20).read_to_end(&mut buf).ok()?;
    }
    Some(buf)
}

// ── options.txt: resourcePacks:[…] ──

fn options_file(game: &Path) -> PathBuf {
    game.join("options.txt")
}

/// The switched-on resource packs in Minecraft's order ("file/<name>" entries only).
fn enabled_resource_packs(game: &Path) -> Vec<String> {
    let text = fs::read_to_string(options_file(game)).unwrap_or_default();
    text.lines()
        .find_map(|l| l.strip_prefix("resourcePacks:"))
        .and_then(|v| serde_json::from_str::<Vec<String>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.strip_prefix("file/").map(str::to_string))
        .collect()
}

/// Sets the resourcePacks line, keeping built-in entries ("vanilla", "fabric", mod packs).
/// Minecraft's list is bottom-first (last = top priority), so a newly switched-on pack goes last.
fn write_resource_packs(game: &Path, file: &str, on: bool) -> Result<(), String> {
    let path = options_file(game);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut list: Vec<String> = text
        .lines()
        .find_map(|l| l.strip_prefix("resourcePacks:"))
        .and_then(|v| serde_json::from_str(v).ok())
        .unwrap_or_else(|| vec!["vanilla".to_string()]);
    let entry = format!("file/{file}");
    list.retain(|p| p != &entry);
    if on {
        list.push(entry.clone());
    }
    let line = format!("resourcePacks:{}", serde_json::to_string(&list).map_err(|e| e.to_string())?);
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            if l.starts_with("resourcePacks:") {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

// ── iris.properties / oculus.properties: shaderPack=… ──

fn shader_config(game: &Path) -> PathBuf {
    // Oculus (Forge port of Iris) uses its own file name; prefer whichever exists.
    let oculus = game.join("config").join("oculus.properties");
    if oculus.exists() && !game.join("config").join("iris.properties").exists() {
        oculus
    } else {
        game.join("config").join("iris.properties")
    }
}

fn active_shader(game: &Path) -> Option<String> {
    let text = fs::read_to_string(shader_config(game)).ok()?;
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_string()));
    let on = get("enableShaders=").map(|v| v == "true").unwrap_or(true);
    get("shaderPack=").filter(|p| on && !p.is_empty())
}

fn write_shader(game: &Path, file: Option<&str>) -> Result<(), String> {
    let path = shader_config(game);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.starts_with("shaderPack=") && !l.starts_with("enableShaders="))
        .map(str::to_string)
        .collect();
    lines.push(format!("shaderPack={}", file.unwrap_or("")));
    lines.push(format!("enableShaders={}", file.is_some()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

// ── commands ──

#[tauri::command]
pub fn list_packs(app: AppHandle, id: String, kind: String) -> Result<Vec<PackEntry>, String> {
    let game = crate::instances::game_dir(&app, &id)?;
    let dir = game.join(folder(&kind)?);
    let resource = kind == "resourcepack";
    let enabled_rp = if resource { enabled_resource_packs(&game) } else { vec![] };
    let shader = if resource { None } else { active_shader(&game) };
    let mut out = Vec::new();
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = e.path();
        let file = e.file_name().to_string_lossy().to_string();
        let is_zip = file.to_lowercase().ends_with(".zip");
        // Shaders also come as folders; skip loose files that are no pack (e.g. option .txt files Iris writes).
        if !(path.is_dir() || is_zip) {
            continue;
        }
        let (description, icon) = if resource {
            let meta = read_from_pack(&path, "pack.mcmeta").and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
            let icon = read_from_pack(&path, "pack.png")
                .filter(|b| b.starts_with(b"\x89PNG"))
                .map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
            (meta.as_ref().and_then(description_of), icon)
        } else {
            (None, None)
        };
        let order = enabled_rp.iter().rev().position(|p| p == &file);
        out.push(PackEntry {
            enabled: if resource { order.is_some() } else { shader.as_deref() == Some(file.as_str()) },
            size: size_of(&path),
            description,
            icon,
            order,
            file,
        });
    }
    out.sort_by(|a, b| b.enabled.cmp(&a.enabled).then(a.order.cmp(&b.order)).then(a.file.to_lowercase().cmp(&b.file.to_lowercase())));
    Ok(out)
}

/// Switches a pack on or off. Shaders: only one at a time, switching one on replaces the other.
#[tauri::command]
pub fn set_pack_enabled(app: AppHandle, id: String, kind: String, file: String, enabled: bool) -> Result<(), String> {
    check_name(&file)?;
    let game = crate::instances::game_dir(&app, &id)?;
    if !game.join(folder(&kind)?).join(&file).exists() {
        return Err(tr!("Datei nicht gefunden.", "File not found."));
    }
    if kind == "resourcepack" {
        write_resource_packs(&game, &file, enabled)
    } else {
        write_shader(&game, enabled.then_some(file.as_str()))
    }
}

/// Deletes a pack (file or folder) and switches it off first.
#[tauri::command]
pub fn delete_pack(app: AppHandle, id: String, kind: String, file: String) -> Result<(), String> {
    check_name(&file)?;
    let game = crate::instances::game_dir(&app, &id)?;
    let path = game.join(folder(&kind)?).join(&file);
    if kind == "resourcepack" {
        let _ = write_resource_packs(&game, &file, false);
    } else if active_shader(&game).as_deref() == Some(file.as_str()) {
        let _ = write_shader(&game, None);
    }
    if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) }
        .map_err(|e| tr!("Löschen fehlgeschlagen: {e}", "Could not delete: {e}"))
}

#[tauri::command]
pub fn open_pack_folder(app: AppHandle, id: String, kind: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::instances::game_dir(&app, &id)?.join(folder(&kind)?);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| tr!("Ordner konnte nicht geöffnet werden: {e}", "Could not open the folder: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_pack_line_round_trip() {
        let dir = std::env::temp_dir().join(format!("kubiq-packs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("options.txt"), "fov:0.0\nresourcePacks:[\"vanilla\",\"fabric\"]\nlang:de_de\n").unwrap();
        write_resource_packs(&dir, "A.zip", true).unwrap();
        write_resource_packs(&dir, "B.zip", true).unwrap();
        assert_eq!(enabled_resource_packs(&dir), ["A.zip", "B.zip"]);
        write_resource_packs(&dir, "A.zip", false).unwrap();
        let text = fs::read_to_string(dir.join("options.txt")).unwrap();
        assert!(text.contains("resourcePacks:[\"vanilla\",\"fabric\",\"file/B.zip\"]") && text.contains("lang:de_de"));
        write_shader(&dir, Some("Complementary.zip")).unwrap();
        assert_eq!(active_shader(&dir).as_deref(), Some("Complementary.zip"));
        write_shader(&dir, None).unwrap();
        assert_eq!(active_shader(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_and_descriptions() {
        assert!(check_name("../x").is_err() && check_name("a/b").is_err() && check_name("Faithful 32x.zip").is_ok());
        let meta: serde_json::Value = serde_json::from_str(r#"{"pack":{"description":[{"text":"§6Faithful"},{"text":" 32x"}]}}"#).unwrap();
        assert_eq!(description_of(&meta).as_deref(), Some("Faithful 32x"));
    }
}
