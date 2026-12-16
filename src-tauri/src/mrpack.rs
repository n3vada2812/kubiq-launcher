//! Modrinth modpacks (`.mrpack`) – import and export.
//!
//! An .mrpack is a zip file (https://support.modrinth.com/en/articles/8802351):
//!
//! ```text
//! modrinth.index.json   ← name, Minecraft + loader version, and a list of files to download
//! overrides\            ← files copied into the game folder as they are (configs, …)
//! client-overrides\     ← same, but only for the game (not for servers)
//! ```
//!
//! The mods themselves are usually NOT inside – only their download links + checksums.
//! That keeps packs tiny, so you can send one to a friend on Discord. Kubiq, the Modrinth App,
//! Prism Launcher and others can all open them.

use crate::download::{self, Job};
use crate::instances::{self, Instance, Loader, NewInstance};
use crate::{loaders, modrinth, mods};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Index {
    pub(crate) format_version: u32,
    pub(crate) game: String,
    pub(crate) version_id: String,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) summary: Option<String>,
    pub(crate) files: Vec<PackFile>,
    pub(crate) dependencies: HashMap<String, String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PackFile {
    pub(crate) path: String,
    pub(crate) hashes: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) env: Option<HashMap<String, String>>,
    pub(crate) downloads: Vec<String>,
    pub(crate) file_size: u64,
}

/// Progress for the UI while importing: `import-progress` { stage, done, total }.
#[derive(Serialize, Clone)]
struct Progress<'a> {
    stage: &'a str,
    done: u64,
    total: u64,
}

pub fn emit_progress(app: &AppHandle, stage: &str, done: u64, total: u64) {
    let _ = app.emit("import-progress", Progress { stage, done, total });
}

/// A path from a modpack must stay inside the game folder: no "..", no "C:\", no "\\server".
/// Otherwise a malicious pack could write anywhere on the PC.
pub(crate) fn safe_relative(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if path.is_empty() || p.is_absolute() || path.contains(':') {
        return None;
    }
    p.components().all(|c| matches!(c, Component::Normal(_))).then(|| p.to_path_buf())
}

/// The .mrpack rules only allow downloads from these hosts.
fn allowed_url(url: &str) -> bool {
    const HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
    reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| HOSTS.contains(&h)))
}

/// Which loader + version a pack wants, from its `dependencies`.
fn loader_of(deps: &HashMap<String, String>) -> (Loader, Option<String>) {
    for (key, loader) in [
        ("fabric-loader", Loader::Fabric),
        ("quilt-loader", Loader::Quilt),
        ("neoforge", Loader::NeoForge),
        ("forge", Loader::Forge),
    ] {
        if let Some(v) = deps.get(key) {
            return (loader, Some(v.clone()));
        }
    }
    (Loader::Vanilla, None)
}

/// Reads the index and all override files out of the zip (blocking disk work).
pub(crate) fn read_pack(path: &Path) -> Result<(Index, Vec<(PathBuf, Vec<u8>)>), String> {
    let file = std::fs::File::open(path).map_err(|e| tr!("Datei lässt sich nicht öffnen: {e}", "Could not open the file: {e}"))?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| tr!("Das ist keine gültige .mrpack-Datei.", "That is not a valid .mrpack file."))?;
    let index: Index = {
        let mut f = zip.by_name("modrinth.index.json").map_err(|_| tr!("In der Datei fehlt modrinth.index.json.", "The file has no modrinth.index.json."))?;
        let mut text = String::new();
        f.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| tr!("modrinth.index.json ist kaputt: {e}", "modrinth.index.json is broken: {e}"))?
    };
    if index.game != "minecraft" {
        return Err(tr!("Das Modpack ist nicht für Minecraft.", "The modpack is not for Minecraft."));
    }
    // "overrides" first, then "client-overrides" so the client files win.
    let mut overrides = Vec::new();
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().replace('\\', "/");
            let Some(rel) = name.strip_prefix(prefix).and_then(safe_relative) else { continue };
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            overrides.push((rel, bytes));
        }
    }
    Ok((index, overrides))
}

/// Imports an .mrpack as a new instance.
pub async fn import(app: &AppHandle, path: &Path) -> Result<Instance, String> {
    import_named(app, path, None).await
}

/// Instance name from the pack's own index: "Name Version", but without repeating the version
/// when the author already put it into the name (e.g. "26.3-NeoForge" + "26.3-NeoForge").
fn pack_name(name: &str, version: &str) -> String {
    if version.is_empty() || name.contains(version) { name.to_string() } else { format!("{name} {version}") }
}

/// Like `import`, but with a name to use instead of the one in the pack's index
/// (installs from Modrinth use the project title: authors often fill the index name poorly).
async fn import_named(app: &AppHandle, path: &Path, name: Option<String>) -> Result<Instance, String> {
    emit_progress(app, &tr!("Lese Modpack …", "Reading modpack …"), 0, 0);
    let p = path.to_path_buf();
    let (index, overrides) = tokio::task::spawn_blocking(move || read_pack(&p)).await.map_err(|e| e.to_string())??;
    let game = index.dependencies.get("minecraft").cloned().ok_or_else(|| tr!("Das Modpack sagt nicht, für welche Minecraft-Version es ist.", "The modpack doesn't say which Minecraft version it is for."))?;
    let (loader, mut loader_version) = loader_of(&index.dependencies);
    if loader == Loader::Forge {
        if let Some(v) = &loader_version {
            loader_version = Some(loaders::forge_full_version(&game, v).await);
        }
    }

    // Check every file before creating anything.
    let mut jobs = Vec::new();
    for f in &index.files {
        if f.env.as_ref().and_then(|e| e.get("client")).is_some_and(|c| c == "unsupported") {
            continue; // server-only file
        }
        let rel = safe_relative(&f.path).ok_or_else(|| tr!("Das Modpack enthält einen unsicheren Pfad: {}", "The modpack contains an unsafe path: {}", f.path))?;
        let url = f.downloads.iter().find(|u| allowed_url(u)).ok_or_else(|| tr!("{} hat keinen erlaubten Download-Link.", "{} has no allowed download link.", f.path))?;
        jobs.push((rel, url.clone(), f.hashes.get("sha1").cloned(), f.file_size));
    }

    let name = name.unwrap_or_else(|| pack_name(&index.name, &index.version_id));
    let instance = instances::create(app, NewInstance { name, game_version: game, loader, loader_version })?;
    let result = async {
        let game_dir = instances::game_dir(app, &instance.id)?;
        let jobs: Vec<Job> = jobs
            .into_iter()
            .map(|(rel, url, sha1, size)| Job { url, path: game_dir.join(rel), sha1, size: Some(size) })
            .collect();
        download::fetch_all(jobs, |d, t| emit_progress(app, &tr!("Lade Mods …", "Loading mods …"), d, t)).await?;

        emit_progress(app, &tr!("Kopiere Einstellungen …", "Copying settings …"), 0, 0);
        for (rel, bytes) in overrides {
            let target = game_dir.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        }

        // Files the pack could only link to on CurseForge (Better MC & co.). Right away, so the
        // mod check doesn't flag them as missing. Not fatal: the next start tries again.
        if game_dir.join("config").join("missing_mods_checker.json").exists() {
            emit_progress(app, &tr!("Lade fehlende Modpack-Dateien …", "Loading missing modpack files …"), 0, 0);
            let _ = crate::curseforge::fetch_pack_missing(&game_dir).await;
        }

        emit_progress(app, &tr!("Erkenne Mods …", "Identifying mods …"), 0, 0);
        let mods_dir = game_dir.join("mods");
        std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
        let _guard = mods::LOCK.lock().await;
        // Names and icons are nice to have; without internet they're just missing.
        let _ = mods::identify(&mods_dir).await;
        Ok::<(), String>(())
    }
    .await;
    match result {
        Ok(()) => Ok(instance),
        Err(e) => {
            instances::discard(app, &instance.id);
            Err(e)
        }
    }
}

/// Folders that are copied into the pack as they are (the friend gets the same settings).
/// Worlds (saves) and personal options (options.txt = key bindings, volume, …) stay at home.
const OVERRIDE_DIRS: [&str; 5] = ["config", "defaultconfigs", "kubejs", "scripts", "global_packs"];
/// Folders whose files are linked to Modrinth if possible, otherwise copied.
const CONTENT_DIRS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];

fn sha512_hex(bytes: &[u8]) -> String {
    Sha512::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn add_dir_to_zip<W: Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, base: &Path, dir: &Path, prefix: &str) -> Result<(), String> {
    let options = zip::write::SimpleFileOptions::default();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            add_dir_to_zip(zip, base, &path, prefix)?;
        } else {
            let rel = path.strip_prefix(base).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
            zip.start_file(format!("{prefix}{rel}"), options).map_err(|e| e.to_string())?;
            zip.write_all(&std::fs::read(&path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Writes an instance as .mrpack. Returns how many files had to be copied into the pack
/// because Modrinth doesn't know them (they make the file bigger).
pub async fn export(app: &AppHandle, instance: &Instance, target: &Path) -> Result<usize, String> {
    let game_dir = instances::game_dir(app, &instance.id)?;
    let mut deps = HashMap::from([("minecraft".to_string(), instance.game_version.clone())]);
    if instance.loader != Loader::Vanilla {
        let version = match &instance.loader_version {
            Some(v) => v.clone(),
            None => loaders::default_version(instance.loader, &instance.game_version).await?,
        };
        let (key, v) = match instance.loader {
            Loader::Fabric => ("fabric-loader", version),
            Loader::Quilt => ("quilt-loader", version),
            Loader::NeoForge => ("neoforge", version),
            Loader::Forge => ("forge", loaders::forge_short_version(&instance.game_version, &version)),
            Loader::Vanilla => unreachable!(),
        };
        deps.insert(key.to_string(), v);
    }

    // All switched-on files in mods/, resourcepacks/, shaderpacks/ with their checksums.
    let mut content: Vec<(String, Vec<u8>, String)> = Vec::new(); // (relative path, bytes, sha1)
    for dir in CONTENT_DIRS {
        for entry in std::fs::read_dir(game_dir.join(dir)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !entry.path().is_file() || name.ends_with(".disabled") {
                continue;
            }
            let bytes = std::fs::read(entry.path()).map_err(|e| e.to_string())?;
            let sha1 = download::sha1_hex(&bytes);
            content.push((format!("{dir}/{name}"), bytes, sha1));
        }
    }
    let hashes: Vec<String> = content.iter().map(|(_, _, h)| h.clone()).collect();
    let known = modrinth::versions_by_hash(&hashes).await?;

    let mut files = Vec::new();
    let mut copied: Vec<(String, Vec<u8>)> = Vec::new();
    for (rel, bytes, sha1) in content {
        let remote = known.get(&sha1).and_then(|v| v.files.iter().find(|f| f.hashes.sha1.eq_ignore_ascii_case(&sha1)));
        match remote {
            Some(f) => files.push(PackFile {
                path: rel,
                hashes: HashMap::from([
                    ("sha1".to_string(), sha1),
                    ("sha512".to_string(), f.hashes.sha512.clone().unwrap_or_else(|| sha512_hex(&bytes))),
                ]),
                env: None,
                downloads: vec![f.url.clone()],
                file_size: bytes.len() as u64,
            }),
            None => copied.push((rel, bytes)),
        }
    }

    let index = Index {
        format_version: 1,
        game: "minecraft".into(),
        version_id: "1.0.0".into(),
        name: instance.name.clone(),
        summary: Some("Erstellt mit Kubiq".into()),
        files,
        dependencies: deps,
    };
    let copied_count = copied.len();
    let target = target.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        // Write to a temp file first, so a failure never leaves half a pack behind.
        let tmp = target.with_extension("mrpack.part");
        let out = std::fs::File::create(&tmp).map_err(|e| tr!("Konnte die Datei nicht anlegen: {e}", "Could not create the file: {e}"))?;
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(out));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", options).map_err(|e| e.to_string())?;
        zip.write_all(serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
        for (rel, bytes) in copied {
            zip.start_file(format!("overrides/{rel}"), options).map_err(|e| e.to_string())?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        for dir in OVERRIDE_DIRS {
            add_dir_to_zip(&mut zip, &game_dir, &game_dir.join(dir), "overrides/")?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(copied_count)
}

// ───────────────────────── Tauri commands ─────────────────────────

/// Imports a modpack. Without `path` an "open file" dialog is shown; None = cancelled.
#[tauri::command]
pub async fn import_modpack(app: AppHandle, path: Option<String>) -> Result<Option<Instance>, String> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => {
            let picked = app.dialog().file().set_title(tr!("Modpack öffnen", "Open modpack")).add_filter("Modrinth-Modpack", &["mrpack"]).blocking_pick_file();
            match picked.and_then(|p| p.into_path().ok()) {
                Some(p) => p,
                None => return Ok(None),
            }
        }
    };
    import(&app, &path).await.map(Some)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    /// Files that Modrinth doesn't know and were packed into the file itself.
    pub copied: usize,
}

/// Exports an instance as .mrpack ("Save as" dialog). None = cancelled.
#[tauri::command]
pub async fn export_modpack(app: AppHandle, instance_id: String) -> Result<Option<ExportResult>, String> {
    let instance = instances::load(&app, &instance_id)?;
    let picked = app
        .dialog()
        .file()
        .set_title("Modpack speichern")
        .set_file_name(format!("{}.mrpack", instance.name))
        .add_filter("Modrinth-Modpack", &["mrpack"])
        .blocking_save_file();
    let Some(mut target) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if target.extension().is_none_or(|e| e != "mrpack") {
        target.set_extension("mrpack");
    }
    let copied = export(&app, &instance, &target).await?;
    Ok(Some(ExportResult { path: target.to_string_lossy().into_owned(), copied }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_name_does_not_repeat_version() {
        assert_eq!(pack_name("Cool Pack", "1.2.0"), "Cool Pack 1.2.0");
        assert_eq!(pack_name("26.3-NeoForge", "26.3-NeoForge"), "26.3-NeoForge");
        assert_eq!(pack_name("Cool Pack", ""), "Cool Pack");
    }

    #[test]
    fn rejects_unsafe_paths_and_hosts() {
        assert!(safe_relative("mods/sodium.jar").is_some());
        assert!(safe_relative("../evil.jar").is_none());
        assert!(safe_relative("mods/../../evil.jar").is_none());
        assert!(safe_relative("C:/Windows/evil.dll").is_none());
        assert!(safe_relative("/etc/passwd").is_none());
        assert!(allowed_url("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar"));
        assert!(!allowed_url("http://cdn.modrinth.com/x.jar"));
        assert!(!allowed_url("https://evil.example/x.jar"));
    }

    #[test]
    fn reads_loader() {
        let deps = HashMap::from([("minecraft".to_string(), "1.20.1".to_string()), ("forge".to_string(), "47.4.0".to_string())]);
        assert_eq!(loader_of(&deps), (Loader::Forge, Some("47.4.0".into())));
        assert_eq!(loaders::forge_short_version("1.20.1", "1.20.1-47.4.0"), "47.4.0");
        assert_eq!(loaders::forge_short_version("1.7.10", "1.7.10-10.13.4.1614-1.7.10"), "10.13.4.1614");
    }
}

/// Installs a modpack straight from Modrinth (modpack browser): downloads the .mrpack of
/// `version_id` into a temp folder, checks its SHA-1, then imports it like a file from disk.
#[tauri::command]
pub async fn install_modpack_version(app: AppHandle, version_id: String) -> Result<Instance, String> {
    if version_id.is_empty() || !version_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Ungültige Versions-ID.".into());
    }
    emit_progress(&app, "Lade Modpack-Infos …", 0, 0);
    let version = crate::modrinth::version(&version_id).await?;
    let file = version
        .files
        .iter()
        .find(|f| f.primary && f.filename.ends_with(".mrpack"))
        .or_else(|| version.files.iter().find(|f| f.filename.ends_with(".mrpack")))
        .ok_or("Diese Version hat keine .mrpack-Datei.")?;
    if !allowed_url(&file.url) {
        return Err("Die Modpack-Datei liegt nicht auf Modrinth – aus Sicherheitsgründen abgebrochen.".into());
    }
    let dir = crate::paths::data_dir(&app)?.join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{version_id}.mrpack"));
    emit_progress(&app, "Lade Modpack …", 0, 0);
    crate::download::fetch(&crate::download::Job {
        url: file.url.clone(),
        path: path.clone(),
        sha1: Some(file.hashes.sha1.clone()),
        size: Some(file.size),
    })
    .await?;
    // Project page: its title names the instance, its gallery gives the cover.
    // Neither is required: without it the pack's own name and the block island are used.
    let project = project_page(&version.project_id).await.ok();
    let name = project.as_ref().map(|p| p.title.trim().to_string()).filter(|t| !t.is_empty());
    let result = import_named(&app, &path, name).await;
    let _ = std::fs::remove_file(&path); // the instance has everything now
    match (result, project) {
        (Ok(mut instance), Some(project)) => {
            // A missing picture is no reason to fail the install: the island is shown instead.
            if fetch_cover(&app, &instance.id, &project).await.is_ok() {
                instance.has_cover = true;
            }
            Ok(instance)
        }
        (result, _) => result,
    }
}

async fn project_page(project_id: &str) -> Result<crate::modrinth::ProjectPage, String> {
    if !project_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Ungültige Projekt-ID.".into());
    }
    crate::download::get_json(&format!("https://api.modrinth.com/v2/project/{project_id}")).await
}

/// Uses the modpack's featured gallery picture (or its icon) as the instance cover.
async fn fetch_cover(app: &AppHandle, instance_id: &str, project: &crate::modrinth::ProjectPage) -> Result<(), String> {
    let url = project
        .gallery
        .iter()
        .find(|g| g.featured)
        .or(project.gallery.first())
        .map(|g| g.url.clone())
        .or(project.icon_url.clone())
        .ok_or("Kein Bild.")?;
    if !allowed_url(&url) {
        return Err("Bild liegt nicht auf Modrinth.".into());
    }
    let response = crate::download::client().get(&url).send().await.map_err(|e| crate::download::net_error(&e))?;
    let bytes = response.error_for_status().map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
    crate::instances::store_cover(app, instance_id, &bytes)
}
