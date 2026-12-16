//! CurseForge as a second source in Entdecken: search mods, resource packs and shaders, and
//! install mods (with their required dependencies) into an instance.
//!
//! Rules from CurseForge we follow:
//! - The API key is built in (build.rs) and never in the repo.
//! - Authors can forbid downloads by third-party apps (`allowModDistribution: false`, the file
//!   then has no `downloadUrl`). Kubiq never works around that: it says so and links the page.
//! - Modpacks: a CurseForge pack is a zip with `manifest.json` (file ids) + `overrides/`.
//!   Files the author doesn't let other apps download are listed for the user, never fetched
//!   another way.

use crate::download;
use crate::instances::{self, Loader};
use crate::modrinth::{SearchHit, SearchResult};
use crate::mods::{self, ModEntry};
use serde::Deserialize;
use std::collections::{HashSet, VecDeque};
use tauri::AppHandle;

const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: u32 = 432;
const KEY: Option<&str> = option_env!("KUBIQ_CURSEFORGE_KEY");

fn class_id(kind: &str) -> Result<u32, String> {
    match kind {
        "mod" => Ok(6),
        "resourcepack" => Ok(12),
        "shader" => Ok(6552),
        "modpack" => Ok(4471),
        _ => Err(tr!("Von CurseForge gibt es hier nur Mods, Ressourcenpakete und Shader.", "From CurseForge only mods, resource packs and shaders are available here.")),
    }
}

/// CurseForge's numbers for the loaders.
fn loader_type(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

/// Loader names as they appear in a file's `gameVersions` list.
fn loader_words(loader: Loader) -> &'static [&'static str] {
    match loader {
        Loader::Fabric => &["Fabric"],
        Loader::Quilt => &["Quilt", "Fabric"], // Quilt runs Fabric mods
        Loader::Forge => &["Forge"],
        Loader::NeoForge => &["NeoForge"],
        Loader::Vanilla => &[],
    }
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    total_count: u64,
}

#[derive(Deserialize)]
struct SearchPage {
    data: Vec<CfMod>,
    pagination: Pagination,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
    name: String,
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: f64,
    logo: Option<Image>,
    #[serde(default)]
    authors: Vec<Named>,
    #[serde(default)]
    categories: Vec<Named>,
    #[serde(default)]
    screenshots: Vec<Image>,
    links: Option<Links>,
    allow_mod_distribution: Option<bool>,
    /// 6 mod, 12 resource pack, 6552 shader, 4471 modpack
    #[serde(default)]
    class_id: Option<u32>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Image {
    thumbnail_url: Option<String>,
    /// Full size (used for a modpack's cover picture).
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize, Clone)]
struct Named {
    name: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Links {
    website_url: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    id: u64,
    display_name: String,
    file_name: String,
    /// 1 release, 2 beta, 3 alpha
    release_type: u8,
    file_date: String,
    download_url: Option<String>,
    #[serde(default)]
    hashes: Vec<Hash>,
    #[serde(default)]
    file_length: u64,
    #[serde(default)]
    dependencies: Vec<Dep>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default = "yes")]
    is_available: bool,
    #[serde(default)]
    is_server_pack: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone)]
struct Hash {
    value: String,
    /// 1 = SHA-1, 2 = MD5
    algo: u8,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Dep {
    mod_id: u64,
    /// 3 = required
    relation_type: u8,
}

async fn get<T: serde::de::DeserializeOwned>(url: reqwest::Url) -> Result<T, String> {
    let key = KEY.ok_or_else(|| tr!("CurseForge ist in dieser Version nicht eingerichtet.", "CurseForge is not set up in this version."))?;
    download::client()
        .get(url)
        .header("x-api-key", key)
        .header("Accept", "application/json")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| tr!("CurseForge antwortet nicht: {e}", "CurseForge does not answer: {e}"))?
        .json::<T>()
        .await
        .map_err(|e| tr!("Antwort von CurseForge nicht lesbar: {e}", "Could not read CurseForge's answer: {e}"))
}

/// Only CurseForge's own CDN, so a broken entry can't make Kubiq download from anywhere.
fn allowed_download(url: &str) -> bool {
    url.starts_with("https://edge.forgecdn.net/") || url.starts_with("https://mediafilez.forgecdn.net/")
}

/// Is the CurseForge source available in this build?
#[tauri::command]
pub fn curseforge_available() -> bool {
    KEY.is_some()
}

fn to_hit(m: CfMod) -> SearchHit {
    SearchHit {
        project_id: format!("cf:{}", m.id),
        slug: m.slug,
        title: m.name,
        description: m.summary,
        icon_url: m.logo.and_then(|l| l.thumbnail_url),
        author: m.authors.into_iter().next().map(|a| a.name).unwrap_or_default(),
        downloads: m.download_count.max(0.0) as u64,
        display_categories: m.categories.into_iter().map(|c| c.name).take(4).collect(),
        color: None,
        featured_gallery: m.screenshots.into_iter().find_map(|s| s.thumbnail_url),
    }
}

/// Search on CurseForge, in the same shape as the Modrinth search (ids are "cf:<number>").
#[tauri::command]
pub async fn curseforge_search(kind: String, query: String, game_version: Option<String>, loader: Option<String>, sort: String, offset: u32) -> Result<SearchResult, String> {
    let class = class_id(&kind)?;
    // CurseForge only serves the first 10,000 results.
    let offset = offset.min(9_980);
    let sort_field = match sort.as_str() {
        "downloads" => "6",
        "updated" => "3",
        "newest" => "11",
        _ => "2", // popularity
    };
    let mut params = vec![
        ("gameId", MINECRAFT.to_string()),
        ("classId", class.to_string()),
        ("searchFilter", query.chars().take(100).collect()),
        ("sortField", sort_field.into()),
        ("sortOrder", "desc".into()),
        ("pageSize", "20".into()),
        ("index", offset.to_string()),
    ];
    if let Some(g) = game_version.filter(|g| !g.is_empty() && g.len() <= 32) {
        params.push(("gameVersion", g));
    }
    if kind == "mod" || kind == "modpack" {
        // Quilt: no loader filter, Fabric mods run there too.
        if let Some(t) = loader.as_deref().filter(|l| *l != "quilt").and_then(loader_type) {
            params.push(("modLoaderType", t.to_string()));
        }
    }
    let url = reqwest::Url::parse_with_params(&format!("{API}/mods/search"), &params).map_err(|e| e.to_string())?;
    let page: SearchPage = get(url).await?;
    Ok(SearchResult { hits: page.data.into_iter().map(to_hit).collect(), total_hits: page.pagination.total_count })
}

/// CurseForge id from "cf:123".
fn parse_id(id: &str) -> Result<u64, String> {
    id.strip_prefix("cf:").unwrap_or(id).parse().map_err(|_| tr!("Ungültige CurseForge-Id.", "Invalid CurseForge id."))
}

async fn project(id: u64) -> Result<CfMod, String> {
    let url = reqwest::Url::parse(&format!("{API}/mods/{id}")).map_err(|e| e.to_string())?;
    Ok(get::<Data<CfMod>>(url).await?.data)
}

/// The newest fitting file: for this Minecraft version (and loader, for mods), release before
/// beta, alpha only when nothing else exists.
async fn best_file(id: u64, game: &str, loader: Option<Loader>) -> Result<Option<CfFile>, String> {
    let mut params = vec![("gameVersion", game.to_string()), ("pageSize", "50".to_string())];
    if let Some(t) = loader.filter(|l| *l != Loader::Quilt).and_then(|l| loader_type(&format!("{l:?}").to_lowercase())) {
        params.push(("modLoaderType", t.to_string()));
    }
    let url = reqwest::Url::parse_with_params(&format!("{API}/mods/{id}/files"), &params).map_err(|e| e.to_string())?;
    let mut files: Vec<CfFile> = get::<Data<Vec<CfFile>>>(url).await?.data;
    files.retain(|f| f.is_available && f.game_versions.iter().any(|v| v == game));
    if let Some(l) = loader {
        let words = loader_words(l);
        files.retain(|f| f.game_versions.iter().any(|v| words.contains(&v.as_str())));
    }
    Ok(newest(files))
}

/// Newest file, release before beta, alpha only when nothing else exists.
fn newest(mut files: Vec<CfFile>) -> Option<CfFile> {
    files.retain(|f| f.is_available && !f.is_server_pack);
    // ISO dates sort as text.
    files.sort_by(|a, b| b.file_date.cmp(&a.file_date));
    files.iter().find(|f| f.release_type == 1).or_else(|| files.iter().find(|f| f.release_type == 2)).or(files.first()).cloned()
}

fn sha1_of(f: &CfFile) -> Option<String> {
    f.hashes.iter().find(|h| h.algo == 1).map(|h| h.value.to_lowercase())
}

/// Only a plain file name with the expected ending.
fn safe_name(name: &str, ending: &str) -> Result<String, String> {
    let n = name.replace(['/', '\\', ':'], "_");
    if n.starts_with('.') || !n.to_lowercase().ends_with(ending) {
        return Err(tr!("Unerwarteter Dateiname: {name}", "Unexpected file name: {name}"));
    }
    Ok(n)
}

fn blocked(m: &CfMod) -> String {
    let link = m.links.as_ref().and_then(|l| l.website_url.clone()).unwrap_or_default();
    tr!(
        "Der Autor von {} erlaubt keine Downloads über andere Apps. Lade die Datei auf CurseForge herunter und zieh sie auf die Instanz: {link}",
        "The author of {} does not allow downloads through other apps. Download the file on CurseForge and drop it onto the instance: {link}",
        m.name
    )
}

/// Installs a CurseForge mod plus everything it requires into an instance (mods/), or a
/// resource pack / shader into its folder. Returns the titles that were installed.
#[tauri::command]
pub async fn curseforge_install(app: AppHandle, kind: String, instance_id: String, project_id: String) -> Result<Vec<String>, String> {
    class_id(&kind)?;
    if kind == "modpack" {
        return Err(tr!("Modpacks werden als eigene Instanz installiert.", "Modpacks are installed as their own instance."));
    }
    let instance = instances::load(&app, &instance_id)?;
    let root = parse_id(&project_id)?;

    if kind != "mod" {
        let folder = if kind == "shader" { "shaderpacks" } else { "resourcepacks" };
        let m = project(root).await?;
        let file = best_file(root, &instance.game_version, None)
            .await?
            .ok_or_else(|| tr!("{} gibt es nicht für Minecraft {}.", "{} is not available for Minecraft {}.", m.name, instance.game_version))?;
        let url = file.download_url.clone().filter(|u| allowed_download(u)).ok_or_else(|| blocked(&m))?;
        let name = safe_name(&file.file_name, ".zip")?;
        let path = instances::game_dir(&app, &instance_id)?.join(folder).join(&name);
        download::fetch(&download::Job { url, path, sha1: sha1_of(&file), size: Some(file.file_length) }).await?;
        return Ok(vec![m.name]);
    }

    if instance.loader == Loader::Vanilla {
        return Err(tr!("Vanilla-Instanzen haben keinen Mod-Loader.", "Vanilla instances have no mod loader."));
    }
    mods::ensure_not_running(&app, &instance_id)?;
    let dir = mods::mods_dir(&app, &instance_id)?;
    let _guard = mods::LOCK.lock().await;
    let mut index = mods::read_index(&dir);
    let have: HashSet<u64> = index.iter().filter_map(|e| e.cf_id).collect();

    // 1. Plan: the mod and its required dependencies (breadth first, each project once).
    let mut plan: Vec<(CfMod, CfFile, bool)> = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([(root, false)]);
    while let Some((id, is_dep)) = queue.pop_front() {
        if !seen.insert(id) || (is_dep && have.contains(&id)) || plan.len() > 60 {
            continue;
        }
        let m = project(id).await?;
        let Some(file) = best_file(id, &instance.game_version, Some(instance.loader)).await? else {
            return Err(tr!("{} gibt es nicht für {} {}.", "{} is not available for {} {}.", m.name, instance.loader.label(), instance.game_version));
        };
        if file.download_url.as_deref().is_none_or(|u| !allowed_download(u)) || m.allow_mod_distribution == Some(false) {
            return Err(blocked(&m));
        }
        for d in file.dependencies.iter().filter(|d| d.relation_type == 3) {
            queue.push_back((d.mod_id, true));
        }
        plan.push((m, file, is_dep));
    }

    // 2. Download all into a staging folder first: a failure halfway leaves the pack untouched.
    let staging = dir.join(".kubiq-install-cf");
    let _ = std::fs::remove_dir_all(&staging);
    for (_, file, _) in &plan {
        let name = safe_name(&file.file_name, ".jar")?;
        let url = file.download_url.clone().unwrap_or_default();
        download::fetch(&download::Job { url, path: staging.join(&name), sha1: sha1_of(file), size: Some(file.file_length) })
            .await
            .inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&staging);
            })?;
        // Same malware check as for jars dropped in by hand.
        let bytes = std::fs::read(staging.join(&name)).map_err(|e| e.to_string())?;
        if let Some((_, why)) = crate::security::scan_jar(&bytes, 0).into_iter().find(|(l, _)| matches!(l, crate::security::Level::Danger)) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(tr!("{name} wurde nicht installiert: {why}", "{name} was not installed: {why}"));
        }
    }

    // 3. Move in, replace older files of the same project, record them.
    let mut titles = Vec::new();
    for (m, file, is_dep) in plan {
        let name = safe_name(&file.file_name, ".jar")?;
        std::fs::rename(staging.join(&name), dir.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        if let Some(old) = index.iter().find(|e| e.cf_id == Some(m.id) && e.file_name != name) {
            let _ = std::fs::remove_file(dir.join(&old.file_name));
            let _ = std::fs::remove_file(dir.join(format!("{}.disabled", old.file_name)));
        }
        index.retain(|e| e.cf_id != Some(m.id) && e.file_name != name);
        index.push(ModEntry {
            file_name: name,
            title: m.name.clone(),
            project_id: None,
            version_id: Some(format!("cf:{}", file.id)),
            version_number: Some(file.display_name.clone()),
            icon_url: m.logo.as_ref().and_then(|l| l.thumbnail_url.clone()),
            sha1: sha1_of(&file),
            dependency: is_dep,
            cf_id: Some(m.id),
        });
        mods::write_index(&dir, &index)?;
        titles.push(m.name);
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(titles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_names() {
        assert_eq!(parse_id("cf:238222").unwrap(), 238222);
        assert!(parse_id("cf:abc").is_err());
        assert!(safe_name("../evil.jar", ".jar").is_err());
        assert_eq!(safe_name("a/b.jar", ".jar").unwrap(), "a_b.jar");
        assert!(safe_name(".hidden.jar", ".jar").is_err());
        assert!(safe_name("mod.exe", ".jar").is_err());
        assert!(allowed_download("https://edge.forgecdn.net/files/1/2/a.jar"));
        assert!(!allowed_download("https://evil.example/a.jar"));
    }
}

#[cfg(test)]
mod online {
    use super::*;

    /// cargo test curseforge_live -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn curseforge_live() {
        let r = curseforge_search("mod".into(), "jei".into(), Some("1.21.1".into()), Some("neoforge".into()), "relevance".into(), 0).await.unwrap();
        println!("{} hits, first: {} ({})", r.total_hits, r.hits[0].title, r.hits[0].project_id);
        let id = parse_id(&r.hits[0].project_id).unwrap();
        let f = best_file(id, "1.21.1", Some(Loader::NeoForge)).await.unwrap().unwrap();
        println!("file {} url {:?} deps {}", f.file_name, f.download_url, f.dependencies.len());
        let s = curseforge_search("shader".into(), "".into(), None, None, "downloads".into(), 0).await.unwrap();
        println!("shaders: {}", s.hits.iter().take(3).map(|h| h.title.as_str()).collect::<Vec<_>>().join(", "));
    }
}

// ───────────────────────── Files a modpack couldn't ship ─────────────────────────

/// One entry of `config/missing_mods_checker.json` ("Missing Mods Checker", used by Better MC
/// and other packs on Modrinth): a file the pack needs but may only link to on CurseForge.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackMissing {
    display_name: String,
    /// The exact file name the pack's checker looks for.
    pattern: String,
    url: String,
    destination: String,
}

/// "https://www.curseforge.com/minecraft/mc-mods/falling-tree/download/5010620" → 5010620
fn file_id_of(url: &str) -> Option<u64> {
    let rest = url.strip_prefix("https://www.curseforge.com/minecraft/")?;
    rest.split("/download/").nth(1)?.split(['/', '?']).next()?.parse().ok()
}

async fn post<T: serde::de::DeserializeOwned>(url: &str, body: serde_json::Value) -> Result<T, String> {
    let key = KEY.ok_or_else(|| tr!("CurseForge ist in dieser Version nicht eingerichtet.", "CurseForge is not set up in this version."))?;
    download::client()
        .post(url)
        .header("x-api-key", key)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| tr!("CurseForge antwortet nicht: {e}", "CurseForge does not answer: {e}"))?
        .json::<T>()
        .await
        .map_err(|e| tr!("Antwort von CurseForge nicht lesbar: {e}", "Could not read CurseForge's answer: {e}"))
}

/// What `fetch_pack_missing` did.
pub struct PackFetch {
    pub fetched: Vec<String>,
    /// Display names the author doesn't let other apps download: the pack's own window will ask for them.
    pub blocked: Vec<String>,
}

/// Downloads the files a modpack lists in `config/missing_mods_checker.json` from CurseForge,
/// exactly as listed (same file id, same file name), so the pack's checker is happy and the game
/// starts without its "Missing Mods" window. Without this, Better MC (Fabric and Forge) never got
/// past that window in Kubiq. Only CurseForge's own CDN, checked against CurseForge's SHA-1, and
/// only files the author allows other apps to download. Does nothing when nothing is missing.
pub async fn fetch_pack_missing(game_dir: &std::path::Path) -> Result<PackFetch, String> {
    let mut result = PackFetch { fetched: Vec::new(), blocked: Vec::new() };
    let Ok(text) = std::fs::read_to_string(game_dir.join("config").join("missing_mods_checker.json")) else { return Ok(result) };
    let entries: Vec<PackMissing> = serde_json::from_str(&text).unwrap_or_default();
    let mut wanted: Vec<(u64, PackMissing)> = Vec::new();
    for e in entries {
        // Only plain file names into the content folders, nothing that could escape them.
        // ("datapacks" = global data packs, loaded by mods like Paxi or Open Loader.)
        let safe_name = !e.pattern.is_empty() && !e.pattern.starts_with('.') && !e.pattern.contains(['/', '\\', ':', '*', '?']);
        if !safe_name || !["mods", "resourcepacks", "shaderpacks", "datapacks"].contains(&e.destination.as_str()) {
            continue;
        }
        let dest = game_dir.join(&e.destination);
        if dest.join(&e.pattern).exists() || dest.join(format!("{}.disabled", e.pattern)).exists() {
            continue;
        }
        if let Some(id) = file_id_of(&e.url) {
            wanted.push((id, e));
        }
    }
    if wanted.is_empty() || KEY.is_none() {
        return Ok(result);
    }
    let ids: Vec<u64> = wanted.iter().map(|(id, _)| *id).collect();
    let files: Vec<CfFile> = post::<Data<Vec<CfFile>>>(&format!("{API}/mods/files"), serde_json::json!({ "fileIds": ids })).await?.data;
    for (id, e) in wanted {
        let file = files.iter().find(|f| f.id == id);
        // The file name must be the one the pack expects, or its checker would still complain.
        let Some((file, url)) = file
            .filter(|f| f.file_name == e.pattern)
            .and_then(|f| f.download_url.clone().filter(|u| allowed_download(u)).map(|u| (f, u)))
        else {
            result.blocked.push(e.display_name);
            continue;
        };
        let path = game_dir.join(&e.destination).join(&e.pattern);
        let _ = std::fs::create_dir_all(game_dir.join(&e.destination));
        download::fetch(&download::Job { url, path: path.clone(), sha1: sha1_of(file), size: Some(file.file_length) }).await?;
        if e.destination == "mods" {
            disable_other_copies(&game_dir.join("mods"), &e.pattern);
        }
        result.fetched.push(e.display_name);
    }
    Ok(result)
}

/// The same mod may already be there under another file name (e.g. installed by a mod-check fix
/// from Modrinth). Forge refuses to start with a mod twice, so the other copy is switched off;
/// the pack's own file wins because its checker looks for exactly that one.
fn disable_other_copies(mods: &std::path::Path, keep: &str) {
    let ids = |p: &std::path::Path| -> Vec<String> {
        std::fs::File::open(p).map(|f| crate::modmeta::read_jar(std::io::BufReader::new(f)).own.into_iter().map(|m| m.id).collect()).unwrap_or_default()
    };
    let new_ids = ids(&mods.join(keep));
    if new_ids.is_empty() {
        return;
    }
    for entry in std::fs::read_dir(mods).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == keep || !name.ends_with(".jar") {
            continue;
        }
        if ids(&entry.path()).iter().any(|i| new_ids.contains(i)) {
            let _ = std::fs::rename(entry.path(), mods.join(format!("{name}.disabled")));
        }
    }
}

#[cfg(test)]
mod pack_missing_tests {
    use super::file_id_of;

    #[test]
    fn reads_file_ids() {
        assert_eq!(file_id_of("https://www.curseforge.com/minecraft/mc-mods/falling-tree/download/5010620"), Some(5010620));
        assert_eq!(file_id_of("https://evil.example/minecraft/mc-mods/x/download/1"), None);
        assert_eq!(file_id_of("https://www.curseforge.com/minecraft/mc-mods/x/files"), None);
    }
}

// ───────────────────────── Modpacks ─────────────────────────
//
// A CurseForge modpack file is a zip:
//   manifest.json  ← Minecraft + loader version and a list of (project id, file id)
//   overrides/     ← configs etc., copied into the game folder as they are
// Like .mrpack, the mods themselves are not inside, only their ids.

#[derive(Deserialize)]
struct Manifest {
    minecraft: ManifestGame,
    #[serde(default)]
    files: Vec<ManifestFile>,
    #[serde(default = "default_overrides")]
    overrides: String,
}

fn default_overrides() -> String {
    "overrides".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestGame {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<ManifestLoader>,
}

#[derive(Deserialize)]
struct ManifestLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
struct ManifestFile {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "yes")]
    required: bool,
}

/// "forge-47.2.0" → (Forge, "47.2.0"). Old NeoForge for 1.20.1 writes "neoforge-1.20.1-47.1.84".
fn manifest_loader(game: &str, loaders: &[ManifestLoader]) -> (Loader, Option<String>) {
    let Some(id) = loaders.iter().find(|l| l.primary).or(loaders.first()).map(|l| l.id.as_str()) else {
        return (Loader::Vanilla, None);
    };
    for (prefix, loader) in [("neoforge-", Loader::NeoForge), ("forge-", Loader::Forge), ("fabric-", Loader::Fabric), ("quilt-", Loader::Quilt)] {
        if let Some(v) = id.strip_prefix(prefix) {
            let v = v.strip_prefix(&format!("{game}-")).unwrap_or(v);
            return (loader, Some(v.to_string()));
        }
    }
    (Loader::Vanilla, None)
}

/// Reads manifest.json and the override files out of the zip (blocking disk work).
fn read_cf_pack(path: &std::path::Path) -> Result<(Manifest, Vec<(std::path::PathBuf, Vec<u8>)>), String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| tr!("Datei lässt sich nicht öffnen: {e}", "Could not open the file: {e}"))?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| tr!("Das ist kein gültiges CurseForge-Modpack.", "That is not a valid CurseForge modpack."))?;
    let manifest: Manifest = {
        let mut f = zip.by_name("manifest.json").map_err(|_| tr!("Im Modpack fehlt manifest.json.", "The modpack has no manifest.json."))?;
        let mut text = String::new();
        f.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| tr!("manifest.json ist kaputt: {e}", "manifest.json is broken: {e}"))?
    };
    let prefix = format!("{}/", manifest.overrides.trim_matches('/'));
    let mut overrides = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().replace('\\', "/");
        let Some(rel) = name.strip_prefix(&prefix).and_then(crate::mrpack::safe_relative) else { continue };
        // Java crash dumps can hold the pack author's login token: never copy them.
        if rel.file_name().is_some_and(|n| n.to_string_lossy().starts_with("hs_err_pid")) {
            continue;
        }
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        overrides.push((rel, bytes));
    }
    Ok((manifest, overrides))
}

/// A file of a modpack the author only allows on CurseForge itself: the user downloads it
/// there and drops it onto the instance.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedFile {
    pub title: String,
    pub url: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfPackInstall {
    pub instance: instances::Instance,
    pub blocked: Vec<BlockedFile>,
}

/// Installs a CurseForge modpack as a new instance: the newest file that fits the filters
/// (Minecraft version, loader), or the newest at all.
#[tauri::command]
pub async fn curseforge_install_modpack(app: AppHandle, project_id: String, game_version: Option<String>, loader: Option<String>) -> Result<CfPackInstall, String> {
    use crate::mrpack::emit_progress;
    let id = parse_id(&project_id)?;
    emit_progress(&app, &tr!("Lade Modpack-Infos …", "Loading modpack info …"), 0, 0);
    let pack = project(id).await?;
    if pack.class_id.is_some_and(|c| c != 4471) {
        return Err(tr!("Das ist kein Modpack.", "That is not a modpack."));
    }
    let mut params = vec![("pageSize", "50".to_string())];
    if let Some(g) = game_version.filter(|g| !g.is_empty() && g.len() <= 32) {
        params.push(("gameVersion", g));
    }
    if let Some(t) = loader.as_deref().and_then(loader_type) {
        params.push(("modLoaderType", t.to_string()));
    }
    let url = reqwest::Url::parse_with_params(&format!("{API}/mods/{id}/files"), &params).map_err(|e| e.to_string())?;
    let file = newest(get::<Data<Vec<CfFile>>>(url).await?.data).ok_or_else(|| tr!("Keine passende Version gefunden.", "No fitting version found."))?;
    let url = file.download_url.clone().filter(|u| allowed_download(u)).ok_or_else(|| blocked(&pack))?;

    let dir = crate::paths::data_dir(&app)?.join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("cf-{}.zip", file.id));
    emit_progress(&app, &tr!("Lade Modpack …", "Loading modpack …"), 0, 0);
    download::fetch(&download::Job { url, path: path.clone(), sha1: sha1_of(&file), size: Some(file.file_length) }).await?;
    let result = import_pack(&app, &path, &pack).await;
    let _ = std::fs::remove_file(&path);
    result
}

async fn import_pack(app: &AppHandle, path: &std::path::Path, pack: &CfMod) -> Result<CfPackInstall, String> {
    use crate::mrpack::emit_progress;
    emit_progress(app, &tr!("Lese Modpack …", "Reading modpack …"), 0, 0);
    let p = path.to_path_buf();
    let (manifest, overrides) = tokio::task::spawn_blocking(move || read_cf_pack(&p)).await.map_err(|e| e.to_string())??;
    let game = manifest.minecraft.version.trim().to_string();
    if game.is_empty() {
        return Err(tr!("Das Modpack sagt nicht, für welche Minecraft-Version es ist.", "The modpack doesn't say which Minecraft version it is for."));
    }
    let (loader, mut loader_version) = manifest_loader(&game, &manifest.minecraft.mod_loaders);
    if loader == Loader::Forge {
        if let Some(v) = &loader_version {
            loader_version = Some(crate::loaders::forge_full_version(&game, v).await);
        }
    }

    // File + project details for every entry, a few hundred per request.
    let wanted: Vec<&ManifestFile> = manifest.files.iter().filter(|f| f.required).collect();
    if wanted.len() > 3000 {
        return Err(tr!("Das Modpack ist zu groß.", "The modpack is too big."));
    }
    let mut files: Vec<CfFile> = Vec::new();
    let mut infos: std::collections::HashMap<u64, CfMod> = std::collections::HashMap::new();
    for chunk in wanted.chunks(500) {
        let file_ids: Vec<u64> = chunk.iter().map(|f| f.file_id).collect();
        let mod_ids: Vec<u64> = chunk.iter().map(|f| f.project_id).collect();
        files.extend(post::<Data<Vec<CfFile>>>(&format!("{API}/mods/files"), serde_json::json!({ "fileIds": file_ids })).await?.data);
        for m in post::<Data<Vec<CfMod>>>(&format!("{API}/mods"), serde_json::json!({ "modIds": mod_ids })).await?.data {
            infos.insert(m.id, m);
        }
    }

    let name = pack.name.trim().to_string();
    let instance = instances::create(app, instances::NewInstance { name, game_version: game, loader, loader_version })?;
    let result = async {
        let game_dir = instances::game_dir(app, &instance.id)?;
        let mut jobs = Vec::new();
        let mut blocked_files = Vec::new();
        let mut entries = Vec::new();
        for wanted in &wanted {
            let info = infos.get(&wanted.project_id);
            let page = info.and_then(|m| m.links.as_ref()).and_then(|l| l.website_url.clone()).unwrap_or_else(|| "https://www.curseforge.com/minecraft".into());
            let Some(file) = files.iter().find(|f| f.id == wanted.file_id) else {
                blocked_files.push(BlockedFile { title: info.map(|m| m.name.clone()).unwrap_or_else(|| format!("#{}", wanted.project_id)), url: page });
                continue;
            };
            let title = info.map(|m| m.name.clone()).unwrap_or_else(|| file.display_name.clone());
            let folder = match info.and_then(|m| m.class_id) {
                Some(12) => "resourcepacks",
                Some(6552) => "shaderpacks",
                _ => "mods",
            };
            let file_name = safe_name(&file.file_name, if folder == "mods" { ".jar" } else { ".zip" });
            match (file.download_url.clone().filter(|u| allowed_download(u)), file_name) {
                (Some(url), Ok(file_name)) => {
                    jobs.push(download::Job { url, path: game_dir.join(folder).join(&file_name), sha1: sha1_of(file), size: Some(file.file_length) });
                    if folder == "mods" {
                        entries.push(ModEntry {
                            file_name,
                            title,
                            project_id: None,
                            version_id: Some(format!("cf:{}", file.id)),
                            version_number: Some(file.display_name.clone()),
                            icon_url: info.and_then(|m| m.logo.as_ref()).and_then(|l| l.thumbnail_url.clone()),
                            sha1: sha1_of(file),
                            dependency: false,
                            cf_id: Some(wanted.project_id),
                        });
                    }
                }
                _ => blocked_files.push(BlockedFile { title, url: format!("{}/files/{}", page.trim_end_matches('/'), file.id) }),
            }
        }
        download::fetch_all(jobs, |d, t| emit_progress(app, &tr!("Lade Mods …", "Loading mods …"), d, t)).await?;

        // Same malware check as for every other mod Kubiq installs.
        emit_progress(app, &tr!("Prüfe Mods …", "Checking mods …"), 0, 0);
        let mods_dir = game_dir.join("mods");
        for e in &entries {
            let bytes = std::fs::read(mods_dir.join(&e.file_name)).map_err(|err| format!("{}: {err}", e.file_name))?;
            if let Some((_, why)) = crate::security::scan_jar(&bytes, 0).into_iter().find(|(l, _)| matches!(l, crate::security::Level::Danger)) {
                return Err(tr!("{} wurde nicht installiert: {why}", "{} was not installed: {why}", e.file_name));
            }
        }

        emit_progress(app, &tr!("Kopiere Einstellungen …", "Copying settings …"), 0, 0);
        for (rel, bytes) in overrides {
            let target = game_dir.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        }
        if game_dir.join("config").join("missing_mods_checker.json").exists() {
            let _ = fetch_pack_missing(&game_dir).await;
        }

        emit_progress(app, &tr!("Erkenne Mods …", "Identifying mods …"), 0, 0);
        std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
        let _guard = mods::LOCK.lock().await;
        let mut index = mods::read_index(&mods_dir);
        index.retain(|old| !entries.iter().any(|e| e.file_name == old.file_name));
        index.extend(entries);
        mods::write_index(&mods_dir, &index)?;
        // Jars that came with the overrides get names from Modrinth if it knows them.
        let _ = mods::identify(&mods_dir).await;
        Ok::<Vec<BlockedFile>, String>(blocked_files)
    }
    .await;
    let blocked_files = match result {
        Ok(b) => b,
        Err(e) => {
            instances::discard(app, &instance.id);
            return Err(e);
        }
    };
    let mut instance = instance;
    if pack_cover(app, &instance.id, pack).await.is_ok() {
        instance.has_cover = true;
    }
    Ok(CfPackInstall { instance, blocked: blocked_files })
}

/// The pack's first screenshot (or its logo) as the instance cover. Only CurseForge's own image host.
async fn pack_cover(app: &AppHandle, instance_id: &str, pack: &CfMod) -> Result<(), String> {
    let url = pack
        .screenshots
        .iter()
        .find_map(|s| s.url.clone())
        .or_else(|| pack.logo.as_ref().and_then(|l| l.url.clone().or(l.thumbnail_url.clone())))
        .ok_or("no picture")?;
    if !url.starts_with("https://media.forgecdn.net/") {
        return Err("picture not on CurseForge".into());
    }
    let response = download::client().get(&url).send().await.map_err(|e| download::net_error(&e))?;
    let bytes = response.error_for_status().map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
    instances::store_cover(app, instance_id, &bytes)
}

// ───────────────────────── Updates ─────────────────────────

/// A newer file of a CurseForge mod (for the update assistant in mods.rs).
pub struct CfUpdate {
    pub file_id: u64,
    pub display_name: String,
    pub file_name: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: u64,
}

/// The newest fitting file of a CurseForge mod, if it is newer than `current` (file id) and
/// other apps may download it. Alpha files are never offered as an update.
pub async fn newer_file(cf_id: u64, current: Option<u64>, game: &str, loader: Loader) -> Option<CfUpdate> {
    KEY?;
    let file = best_file(cf_id, game, Some(loader)).await.ok()??;
    // CurseForge file ids only grow: a smaller one would be a downgrade (e.g. beta → older release).
    if file.release_type == 3 || current.is_some_and(|c| file.id <= c) {
        return None;
    }
    let url = file.download_url.clone().filter(|u| allowed_download(u))?;
    let file_name = safe_name(&file.file_name, ".jar").ok()?;
    Some(CfUpdate { file_id: file.id, display_name: file.display_name.clone(), file_name, url, sha1: sha1_of(&file), size: file.file_length })
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    fn l(id: &str, primary: bool) -> ManifestLoader {
        ManifestLoader { id: id.into(), primary }
    }

    #[test]
    fn reads_manifest_loaders() {
        assert_eq!(manifest_loader("1.20.1", &[l("forge-47.2.0", true)]), (Loader::Forge, Some("47.2.0".into())));
        assert_eq!(manifest_loader("1.20.1", &[l("neoforge-1.20.1-47.1.84", true)]), (Loader::NeoForge, Some("47.1.84".into())));
        assert_eq!(manifest_loader("1.21.1", &[l("fabric-0.16.5", false), l("neoforge-21.1.77", true)]), (Loader::NeoForge, Some("21.1.77".into())));
        assert_eq!(manifest_loader("1.21.1", &[]), (Loader::Vanilla, None));
        let m: Manifest = serde_json::from_str(r#"{"minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.2.0","primary":true}]},"files":[{"projectID":1,"fileID":2,"required":true}]}"#).unwrap();
        assert_eq!((m.files[0].project_id, m.files[0].file_id, m.overrides.as_str()), (1, 2, "overrides"));
    }
}

#[cfg(test)]
mod pack_online {
    use super::*;

    /// cargo test curseforge_pack_live -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn curseforge_pack_live() {
        let r = curseforge_search("modpack".into(), "".into(), Some("1.20.1".into()), Some("forge".into()), "downloads".into(), 0).await.unwrap();
        let hit = &r.hits[0];
        println!("pack: {} ({})", hit.title, hit.project_id);
        let id = parse_id(&hit.project_id).unwrap();
        let url = reqwest::Url::parse_with_params(&format!("{API}/mods/{id}/files"), &[("gameVersion", "1.20.1")]).unwrap();
        let file = newest(get::<Data<Vec<CfFile>>>(url).await.unwrap().data).unwrap();
        println!("file {} ({} bytes) url {:?}", file.file_name, file.file_length, file.download_url);
        let dir = std::env::temp_dir().join("kubiq-cf-test");
        let path = dir.join("pack.zip");
        download::fetch(&download::Job { url: file.download_url.clone().unwrap(), path: path.clone(), sha1: sha1_of(&file), size: Some(file.file_length) }).await.unwrap();
        let (m, overrides) = read_cf_pack(&path).unwrap();
        println!("mc {} loader {:?} files {} overrides {}", m.minecraft.version, manifest_loader(&m.minecraft.version, &m.minecraft.mod_loaders), m.files.len(), overrides.len());
        let ids: Vec<u64> = m.files.iter().take(500).map(|f| f.file_id).collect();
        let files: Vec<CfFile> = post::<Data<Vec<CfFile>>>(&format!("{API}/mods/files"), serde_json::json!({ "fileIds": ids })).await.unwrap().data;
        let mids: Vec<u64> = m.files.iter().take(500).map(|f| f.project_id).collect();
        let mods: Vec<CfMod> = post::<Data<Vec<CfMod>>>(&format!("{API}/mods"), serde_json::json!({ "modIds": mids })).await.unwrap().data;
        let blocked = files.iter().filter(|f| f.download_url.as_deref().is_none_or(|u| !allowed_download(u))).count();
        println!("files found {} of {}, blocked {}, mods info {}, classes {:?}", files.len(), ids.len(), blocked, mods.len(), mods.iter().filter_map(|m| m.class_id).collect::<HashSet<_>>());
        let _ = std::fs::remove_dir_all(&dir);
        let upd = newer_file(238222, Some(1), "1.20.1", Loader::Forge).await;
        println!("JEI update test: {:?}", upd.map(|u| u.file_name));
    }
}
