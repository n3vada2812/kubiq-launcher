//! Mod inspector: everything Kubiq knows about one mod file, for the detail panel that opens
//! when you click a mod. Reads the jar itself (description, authors, icon, bundled mods,
//! Java version), the dependency graph (what it needs / who needs it) and the instance's
//! config folder (which config files belong to it).

use crate::{compat, graph, instances, modmeta, mods};
use serde::Serialize;
use std::io::Read;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDetails {
    pub file_name: String,
    /// Full path on disk (for "Im Ordner zeigen").
    pub path: String,
    pub enabled: bool,
    pub size: u64,
    /// Last change of the file, ms since 1970 (≈ when it was installed/updated).
    pub modified: Option<u64>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    /// "Fabric", "Forge", … – what kind of mod file this is.
    pub kind: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub homepage: Option<String>,
    /// The jar's own icon as a data: URL (for mods that didn't come from Modrinth).
    pub icon: Option<String>,
    /// Lowest Java version that can run it.
    pub java: Option<u32>,
    /// Mods packed inside this jar ("jar-in-jar"), e.g. libraries.
    pub bundled: Vec<NameVersion>,
    /// Names of installed mods this one needs.
    pub requires: Vec<String>,
    /// Names of installed mods that need this one (switching it off breaks them).
    pub needed_by: Vec<String>,
    /// Config files that probably belong to this mod (paths relative to the game folder).
    pub configs: Vec<String>,
    /// From mods.json: installed through Kubiq/Modrinth?
    pub project_id: Option<String>,
    /// Installed automatically as a dependency of another mod.
    pub dependency: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NameVersion {
    pub name: String,
    pub version: Option<String>,
}

/// Small standard base64 encoder, so the icon can be shown without an extra crate.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Reads the icon out of the jar. Only PNGs up to 512 KB (some mods ship huge images).
fn read_icon(path: &std::path::Path, inner: &str) -> Option<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut file = zip.by_name(inner.trim_start_matches('/')).ok()?;
    if file.size() > 512 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    bytes.starts_with(b"\x89PNG").then(|| format!("data:image/png;base64,{}", base64(&bytes)))
}

/// Config files whose name contains the mod id ("sodium-options.json" for "sodium").
/// Ids shorter than 4 letters would match far too much, so they are skipped.
fn configs_for(game: &std::path::Path, ids: &[String]) -> Vec<String> {
    let ids: Vec<String> = ids.iter().filter(|i| i.len() >= 4).map(|i| i.replace('_', "").replace('-', "")).collect();
    if ids.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    fn walk(base: &std::path::Path, dir: &std::path::Path, depth: u8, ids: &[String], out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase().replace(['_', '-'], "");
            if ids.iter().any(|id| name.contains(id.as_str())) {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            } else if p.is_dir() && depth < 2 {
                walk(base, &p, depth + 1, ids, out);
            }
        }
    }
    walk(game, &game.join("config"), 0, &ids, &mut out);
    out.sort();
    out.truncate(30);
    out
}

#[tauri::command]
pub fn mod_details(app: AppHandle, instance_id: String, file_name: String) -> Result<ModDetails, String> {
    if file_name.contains(['/', '\\']) || file_name.contains("..") || !file_name.ends_with(".jar") {
        return Err(tr!("Ungültiger Dateiname.", "Invalid file name."));
    }
    let dir = mods::mods_dir(&app, &instance_id)?;
    let game = instances::game_dir(&app, &instance_id)?;
    let on = dir.join(&file_name);
    let (path, enabled) = if on.exists() { (on, true) } else { (dir.join(format!("{file_name}.disabled")), false) };
    let meta_fs = std::fs::metadata(&path).map_err(|_| tr!("{file_name} gibt es nicht mehr.", "{file_name} no longer exists."))?;
    let jar = modmeta::read_jar(std::io::BufReader::new(std::fs::File::open(&path).map_err(|e| e.to_string())?));

    // Who needs whom: same graph as the "Abhängigkeiten" map.
    let all = compat::scan(&dir);
    let g = graph::build(&all);
    let name_of = |f: &str| g.iter().find(|m| m.file_name == f).map(|m| m.name.clone()).unwrap_or_else(|| f.trim_end_matches(".jar").to_string());
    let me = g.iter().find(|m| m.file_name == file_name);
    let requires = me.map(|m| m.requires.iter().map(|f| name_of(f)).collect()).unwrap_or_default();
    let mut needed_by: Vec<String> =
        g.iter().filter(|m| m.enabled && m.requires.iter().any(|r| *r == file_name)).map(|m| m.name.clone()).collect();
    needed_by.sort();

    let main = jar.own.first();
    let ids: Vec<String> = jar.own.iter().map(|m| m.id.clone()).collect();
    let entry = mods::read_index(&dir).into_iter().find(|e| e.file_name == file_name);
    let icon = main.and_then(|m| m.info.icon.as_deref()).and_then(|i| read_icon(&path, i));

    Ok(ModDetails {
        path: path.to_string_lossy().into_owned(),
        enabled,
        size: meta_fs.len(),
        modified: meta_fs.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64),
        id: main.map(|m| m.id.clone()),
        name: main.map(|m| m.name.clone()),
        version: main.and_then(|m| m.version.clone()),
        kind: main.map(|m| m.kind.label().to_string()),
        description: main.and_then(|m| m.info.description.clone()),
        authors: main.map(|m| m.info.authors.clone()).unwrap_or_default(),
        homepage: main.and_then(|m| m.info.homepage.clone()).filter(|h| h.starts_with("https://") || h.starts_with("http://")),
        icon,
        java: jar.java,
        bundled: jar.nested.iter().map(|m| NameVersion { name: m.name.clone(), version: m.version.clone() }).collect(),
        requires,
        needed_by,
        configs: configs_for(&game, &ids),
        project_id: entry.as_ref().and_then(|e| e.project_id.clone()),
        dependency: entry.is_some_and(|e| e.dependency),
        file_name,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_standard() {
        assert_eq!(super::base64(b"Man"), "TWFu");
        assert_eq!(super::base64(b"Ma"), "TWE=");
        assert_eq!(super::base64(b"M"), "TQ==");
        assert_eq!(super::base64(b""), "");
    }
}
