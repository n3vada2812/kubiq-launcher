//! "Vergleichen": what is different between this instance and another one, or an .mrpack
//! (e.g. the new version a friend sent). Mods are matched by their Modrinth project (found
//! via the file's SHA-1), so "sodium-0.5.jar" and "sodium-0.6.jar" count as the same mod in
//! another version, not as one removed and one added. Configs are compared by content.

use crate::{download, instances, modrinth, mods};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Folders whose files count as "configs" in the comparison.
const CONFIG_DIRS: [&str; 4] = ["config", "defaultconfigs", "kubejs", "scripts"];

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiffMod {
    pub title: String,
    pub version: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffChange {
    pub title: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffResult {
    pub left: String,
    pub right: String,
    /// Only on the right side (the other instance / the pack).
    pub added: Vec<DiffMod>,
    /// Only on the left side (this instance).
    pub removed: Vec<DiffMod>,
    pub changed: Vec<DiffChange>,
    pub same: usize,
    pub configs_added: Vec<String>,
    pub configs_removed: Vec<String>,
    pub configs_changed: Vec<String>,
}

/// One mod on one side, before matching: its file's SHA-1 plus what we already know.
struct Raw {
    sha1: String,
    file_name: String,
    title: Option<String>,
    version: Option<String>,
    project: Option<String>,
}

/// Both sides as "key → mod" (key = Modrinth project id, or the file name if Modrinth doesn't
/// know the file) plus "config path → SHA-1".
struct Side {
    name: String,
    mods: Vec<Raw>,
    configs: BTreeMap<String, String>,
}

fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, out);
        } else if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(base), std::fs::read(&p)) {
            out.insert(rel.to_string_lossy().replace('\\', "/"), download::sha1_hex(&bytes));
        }
    }
}

fn instance_side(app: &AppHandle, id: &str) -> Result<Side, String> {
    let inst = instances::load(app, id)?;
    let game = instances::game_dir(app, id)?;
    let dir = mods::mods_dir(app, id)?;
    let mut list = Vec::new();
    // Only switched-on mods: those are what the game actually runs with.
    for m in mods::list(&dir).into_iter().filter(|m| m.enabled) {
        let sha1 = match &m.entry.sha1 {
            Some(s) => s.clone(),
            None => std::fs::read(dir.join(&m.entry.file_name)).map(|b| download::sha1_hex(&b)).unwrap_or_default(),
        };
        list.push(Raw {
            sha1,
            file_name: m.entry.file_name.clone(),
            title: Some(m.entry.title.clone()),
            version: m.entry.version_number.clone(),
            project: m.entry.project_id.clone(),
        });
    }
    let mut configs = BTreeMap::new();
    for d in CONFIG_DIRS {
        walk(&game, &game.join(d), &mut configs);
    }
    Ok(Side { name: inst.name, mods: list, configs })
}

fn pack_side(path: &Path) -> Result<Side, String> {
    let (index, overrides) = crate::mrpack::read_pack(path)?;
    let mut list = Vec::new();
    for f in index.files.iter().filter(|f| f.path.starts_with("mods/") && f.path.ends_with(".jar")) {
        // Packs may skip client-unsupported files; those don't run in the game either.
        if f.env.as_ref().and_then(|e| e.get("client")).is_some_and(|c| c == "unsupported") {
            continue;
        }
        list.push(Raw {
            sha1: f.hashes.get("sha1").cloned().unwrap_or_default(),
            file_name: f.path.trim_start_matches("mods/").to_string(),
            title: None,
            version: None,
            project: None,
        });
    }
    let mut configs = BTreeMap::new();
    for (rel, bytes) in &overrides {
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel.starts_with("mods/") && rel.ends_with(".jar") {
            list.push(Raw { sha1: download::sha1_hex(bytes), file_name: rel[5..].to_string(), title: None, version: None, project: None });
        } else if CONFIG_DIRS.iter().any(|d| rel.starts_with(&format!("{d}/"))) {
            configs.insert(rel, download::sha1_hex(bytes));
        }
    }
    let name = format!("{} {}", index.name, index.version_id);
    Ok(Side { name, mods: list, configs })
}

/// Fills in project ids, versions and titles from Modrinth (one request for all files), then
/// returns the mods keyed by project (or file name for files Modrinth doesn't know).
async fn resolve(sides: [&mut Side; 2]) -> [HashMap<String, (String, Option<String>)>; 2] {
    let hashes: Vec<String> = sides.iter().flat_map(|s| s.mods.iter()).filter(|m| m.project.is_none() || m.version.is_none()).map(|m| m.sha1.clone()).collect();
    let found = modrinth::versions_by_hash(&hashes).await.unwrap_or_default(); // offline: file names only
    let [a, b] = sides;
    for side in [&mut *a, &mut *b] {
        for m in &mut side.mods {
            if let Some(v) = found.get(&m.sha1) {
                m.project.get_or_insert_with(|| v.project_id.clone());
                m.version.get_or_insert_with(|| v.version_number.clone());
            }
        }
    }
    let missing: Vec<String> = {
        let mut ids: Vec<String> = [&*a, &*b].iter().flat_map(|s| s.mods.iter()).filter(|m| m.title.is_none()).filter_map(|m| m.project.clone()).collect();
        ids.sort();
        ids.dedup();
        ids
    };
    let titles: HashMap<String, String> = modrinth::projects(&missing).await.unwrap_or_default().into_iter().map(|p| (p.id, p.title)).collect();
    let key = |m: &Raw| m.project.clone().unwrap_or_else(|| m.file_name.to_lowercase());
    let map = |s: &Side| -> HashMap<String, (String, Option<String>)> {
        s.mods
            .iter()
            .map(|m| {
                let title = m.title.clone().or_else(|| m.project.as_ref().and_then(|p| titles.get(p).cloned())).unwrap_or_else(|| m.file_name.trim_end_matches(".jar").to_string());
                (key(m), (title, m.version.clone()))
            })
            .collect()
    };
    [map(a), map(b)]
}

async fn compare(mut left: Side, mut right: Side) -> DiffResult {
    let [l, r] = resolve([&mut left, &mut right]).await;
    let mut out = DiffResult {
        left: left.name.clone(),
        right: right.name.clone(),
        added: Vec::new(),
        removed: Vec::new(),
        changed: Vec::new(),
        same: 0,
        configs_added: Vec::new(),
        configs_removed: Vec::new(),
        configs_changed: Vec::new(),
    };
    for (k, (title, version)) in &l {
        match r.get(k) {
            None => out.removed.push(DiffMod { title: title.clone(), version: version.clone() }),
            Some((_, v2)) if v2 != version => out.changed.push(DiffChange { title: title.clone(), from: version.clone(), to: v2.clone() }),
            Some(_) => out.same += 1,
        }
    }
    for (k, (title, version)) in &r {
        if !l.contains_key(k) {
            out.added.push(DiffMod { title: title.clone(), version: version.clone() });
        }
    }
    for (p, h) in &left.configs {
        match right.configs.get(p) {
            None => out.configs_removed.push(p.clone()),
            Some(h2) if h2 != h => out.configs_changed.push(p.clone()),
            _ => {}
        }
    }
    out.configs_added = right.configs.keys().filter(|p| !left.configs.contains_key(*p)).cloned().collect();
    let by_title = |a: &DiffMod, b: &DiffMod| a.title.to_lowercase().cmp(&b.title.to_lowercase());
    out.added.sort_by(by_title);
    out.removed.sort_by(by_title);
    out.changed.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

/// Tauri command: compares an instance with another instance (`other` = its id) or, with
/// `other` = None, with an .mrpack chosen in a file dialog. None result = dialog cancelled.
#[tauri::command]
pub async fn compare_modpacks(app: AppHandle, instance_id: String, other: Option<String>) -> Result<Option<DiffResult>, String> {
    let left = instance_side(&app, &instance_id)?;
    let right = match other {
        Some(id) => instance_side(&app, &id)?,
        None => {
            let picked = app.dialog().file().set_title("Modpack zum Vergleichen").add_filter("Modrinth-Modpack", &["mrpack"]).blocking_pick_file();
            let Some(path): Option<PathBuf> = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
            tokio::task::spawn_blocking(move || pack_side(&path)).await.map_err(|e| e.to_string())??
        }
    };
    Ok(Some(compare(left, right).await))
}
