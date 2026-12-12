//! Talking to Modrinth (https://docs.modrinth.com/api/) – free, no API key.
//!
//! - search:   find mods for a loader + game version
//! - versions: all files of one mod, filtered to what fits the instance
//! - projects: names and icons for a list of mod ids

use crate::download;
use crate::instances::Loader;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const API: &str = "https://api.modrinth.com/v2";

/// Modrinth's name(s) for a loader. Quilt can also run most Fabric mods.
pub fn loader_names(loader: Loader) -> &'static [&'static str] {
    match loader {
        Loader::Vanilla => &[],
        Loader::Fabric => &["fabric"],
        Loader::Quilt => &["quilt", "fabric"],
        Loader::Forge => &["forge"],
        Loader::NeoForge => &["neoforge"],
    }
}

// ───────────────────────── Search ─────────────────────────

#[derive(Deserialize, Serialize, Clone)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub author: String,
    pub downloads: u64,
    #[serde(default)]
    pub display_categories: Vec<String>,
    /// The project's main color (RGB as a number), picked by Modrinth from the icon.
    /// Gives every card its own tint instead of one dark grey.
    #[serde(default)]
    pub color: Option<u32>,
    /// Title picture from the project's gallery, if the author chose one.
    #[serde(default)]
    pub featured_gallery: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_hits: u64,
}

/// Mod search. Loader and game version are optional: without a target instance Entdecken
/// shows every mod, and the "Hinzufügen" dialog picks a fitting version later.
pub async fn search(query: &str, loader: Option<Loader>, game: Option<&str>, sort: &str, offset: u32) -> Result<SearchResult, String> {
    // Facets: inner lists are OR, outer list is AND.
    let mut facets = vec![serde_json::json!(["project_type:mod"])];
    if let Some(game) = game {
        facets.push(serde_json::json!([format!("versions:{game}")]));
    }
    if let Some(loader) = loader {
        let loaders: Vec<String> = loader_names(loader).iter().map(|l| format!("categories:{l}")).collect();
        facets.push(serde_json::json!(loaders));
    }
    let facets = serde_json::Value::Array(facets).to_string();
    let index = match sort {
        "downloads" | "newest" | "updated" | "follows" => sort,
        _ => "relevance",
    };
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/search"),
        &[
            ("query", query),
            ("facets", &facets),
            ("index", index),
            ("limit", "20"),
            ("offset", &offset.to_string()),
        ],
    )
    .map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await.map_err(|e| tr!("Modrinth-Suche fehlgeschlagen: {e}", "Modrinth search failed: {e}"))
}

// ───────────────────────── Versions ─────────────────────────

#[derive(Deserialize, Clone, Debug)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    pub version_type: String,
    /// Release notes written by the mod author (Markdown). Shown as "Was ist neu".
    #[serde(default)]
    pub changelog: Option<String>,
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub hashes: Hashes,
    pub size: u64,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Hashes {
    pub sha1: String,
    #[serde(default)]
    pub sha512: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    /// "required", "optional", "incompatible" or "embedded"
    pub dependency_type: String,
}

impl Version {
    /// The main jar (Modrinth marks one file as primary; otherwise take the first).
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

/// All versions of a mod that fit this loader + game version, newest first.
pub async fn versions(project: &str, loader: Loader, game: &str) -> Result<Vec<Version>, String> {
    let loaders = serde_json::to_string(loader_names(loader)).map_err(|e| e.to_string())?;
    let games = serde_json::to_string(&[game]).map_err(|e| e.to_string())?;
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/project/{project}/version"),
        &[("loaders", loaders.as_str()), ("game_versions", games.as_str())],
    )
    .map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await
}

/// The version to install: newest stable release, or newest of any kind if there is no release.
pub async fn best_version(project: &str, loader: Loader, game: &str) -> Result<Option<Version>, String> {
    let list = versions(project, loader, game).await?;
    let release = list.iter().find(|v| v.version_type == "release").cloned();
    Ok(release.or_else(|| list.into_iter().next()))
}

pub async fn version(id: &str) -> Result<Version, String> {
    download::get_json(&format!("{API}/version/{id}")).await
}

// ───────────────────────── Projects ─────────────────────────

#[derive(Deserialize, Clone, Debug)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub icon_url: Option<String>,
    /// "required" | "optional" | "unsupported" | "unknown"
    #[serde(default)]
    pub server_side: Option<String>,
}

/// Names and icons for several mods in one request.
pub async fn projects(ids: &[String]) -> Result<Vec<Project>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let list = serde_json::to_string(ids).map_err(|e| e.to_string())?;
    let url = reqwest::Url::parse_with_params(&format!("{API}/projects"), &[("ids", list.as_str())]).map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await
}

// ───────────────────────── Look up files by checksum ─────────────────────────
//
// Every file on Modrinth is known by its SHA-1. So for any jar (from another launcher, dropped
// in by hand, inside a modpack) we can ask "which mod and version is this?" – and "is there a
// newer one for my loader + Minecraft version?". Both work for hundreds of files in one request.

/// Which Modrinth version each file is. Files Modrinth doesn't know are simply missing in the map.
pub async fn versions_by_hash(sha1s: &[String]) -> Result<HashMap<String, Version>, String> {
    if sha1s.is_empty() {
        return Ok(HashMap::new());
    }
    let body = serde_json::json!({ "hashes": sha1s, "algorithm": "sha1" });
    download::post_json(&format!("{API}/version_files"), &body).await
}

/// The newest version for each file that fits the loader + game version.
pub async fn latest_by_hash(sha1s: &[String], loader: Loader, game: &str) -> Result<HashMap<String, Version>, String> {
    if sha1s.is_empty() {
        return Ok(HashMap::new());
    }
    let body = serde_json::json!({
        "hashes": sha1s,
        "algorithm": "sha1",
        "loaders": loader_names(loader),
        "game_versions": [game],
    });
    download::post_json(&format!("{API}/version_files/update"), &body).await
}

/// Tauri command for the mod browser.
#[tauri::command]
pub async fn search_mods(
    query: String,
    loader: Option<Loader>,
    game_version: Option<String>,
    sort: String,
    offset: u32,
) -> Result<SearchResult, String> {
    if loader == Some(Loader::Vanilla) {
        return Err(tr!("Vanilla-Instanzen haben keine Mods. Wähle eine Instanz mit Fabric, Forge, NeoForge oder Quilt.", "Vanilla instances have no mods. Pick an instance with Fabric, Forge, NeoForge or Quilt."));
    }
    search(&query, loader, game_version.as_deref(), &sort, offset).await
}

// ───────────────────────── One search for every kind, with filters ─────────────────────────
//
// Entdecken's filter bar (like Prism): Minecraft version, loader and categories ("adventure",
// "magic", "optimization" …) for mods, modpacks, resource packs and shaders alike.

/// Safe Modrinth tag: lowercase letters, digits and dashes (goes into the facet JSON).
fn plain_tag(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn search_projects(
    kind: String,
    query: String,
    game_version: Option<String>,
    loader: Option<String>,
    categories: Vec<String>,
    sort: String,
    offset: u32,
) -> Result<SearchResult, String> {
    if !["mod", "modpack", "resourcepack", "shader"].contains(&kind.as_str()) {
        return Err(tr!("Unbekannte Art.", "Unknown kind."));
    }
    // Facets: inner lists are OR, outer list is AND (so every picked category must match).
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{kind}")]];
    if let Some(g) = game_version.filter(|g| !g.is_empty()) {
        facets.push(vec![format!("versions:{g}")]);
    }
    if let Some(l) = loader.filter(|l| ["fabric", "quilt", "forge", "neoforge"].contains(&l.as_str())) {
        // Quilt runs Fabric mods too, so a Quilt filter also shows those (only for mods).
        if l == "quilt" && kind == "mod" {
            facets.push(vec!["categories:quilt".into(), "categories:fabric".into()]);
        } else {
            facets.push(vec![format!("categories:{l}")]);
        }
    }
    for c in categories.iter().take(8) {
        if !plain_tag(c) {
            return Err(tr!("Ungültige Kategorie.", "Invalid category."));
        }
        facets.push(vec![format!("categories:{c}")]);
    }
    let facets = serde_json::to_string(&facets).map_err(|e| e.to_string())?;
    let index = match sort.as_str() {
        "downloads" | "newest" | "updated" | "follows" => sort.as_str(),
        _ => "relevance",
    };
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/search"),
        &[("query", query.as_str()), ("facets", &facets), ("index", index), ("limit", "20"), ("offset", &offset.to_string())],
    )
    .map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await.map_err(|e| tr!("Modrinth-Suche fehlgeschlagen: {e}", "Modrinth search failed: {e}"))
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Category {
    pub name: String,
    pub project_type: String,
    /// "categories", "features", "resolutions", "performance impact" …
    pub header: String,
}

/// Modrinth's category list (all kinds); the UI picks the ones for the current tab.
#[tauri::command]
pub async fn project_categories() -> Result<Vec<Category>, String> {
    download::get_json(&format!("{API}/tag/category")).await
}

// ───────────────────────── Project pages (mod/modpack detail view) ─────────────────────────
//
// Everything the detail page shows: long description (Markdown), picture gallery, numbers,
// links, team and the version list. Modpacks use the same endpoints as mods.

#[derive(Deserialize, Serialize, Clone)]
pub struct GalleryImage {
    /// Small preview (about 350px).
    pub url: String,
    /// Full-size picture, for the big view.
    pub raw_url: Option<String>,
    #[serde(default)]
    pub featured: bool,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct DonationLink {
    pub platform: String,
    pub url: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct License {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct ProjectPage {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    /// Long description in Markdown (may contain some HTML; the UI sanitizes it).
    pub body: String,
    pub icon_url: Option<String>,
    /// Main color from the icon (0xRRGGBB): tints the banner when there is no picture.
    #[serde(default)]
    pub color: Option<u32>,
    pub project_type: String,
    pub downloads: u64,
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    pub published: String,
    pub updated: String,
    pub license: Option<License>,
    pub client_side: Option<String>,
    pub server_side: Option<String>,
    pub source_url: Option<String>,
    pub issues_url: Option<String>,
    pub wiki_url: Option<String>,
    pub discord_url: Option<String>,
    #[serde(default)]
    pub donation_urls: Vec<DonationLink>,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
    /// Usernames, filled from /members. Modrinth's own "team" field is just an id, so it is
    /// not read from the project JSON (that clash made the page fail to load).
    #[serde(skip_deserializing)]
    pub team: Vec<String>,
}

#[derive(Deserialize)]
struct Member {
    user: MemberUser,
    role: String,
}
#[derive(Deserialize)]
struct MemberUser {
    username: String,
}

/// One version as listed on the detail page.
#[derive(Deserialize, Serialize, Clone)]
pub struct VersionInfo {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub downloads: u64,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    pub changelog: Option<String>,
}

#[tauri::command]
pub async fn project_page(id: String) -> Result<ProjectPage, String> {
    // Ids/slugs are letters, digits, - and _ only; anything else could change the URL path.
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(tr!("Ungültige Projekt-ID.", "Invalid project id."));
    }
    let (project_url, members_url) = (format!("{API}/project/{id}"), format!("{API}/project/{id}/members"));
    // Both requests at the same time.
    let (project, members) = futures::join!(
        download::get_json::<ProjectPage>(&project_url),
        download::get_json::<Vec<Member>>(&members_url),
    );
    let mut project = project.map_err(|e| format!("Modrinth: {e}"))?;
    // Owner first, then the rest of the team.
    let mut members = members.unwrap_or_default();
    members.sort_by_key(|m| m.role.to_lowercase() != "owner");
    project.team = members.into_iter().map(|m| m.user.username).collect();
    // Featured pictures first.
    project.gallery.sort_by_key(|g| !g.featured);
    Ok(project)
}

#[tauri::command]
pub async fn project_versions(id: String) -> Result<Vec<VersionInfo>, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(tr!("Ungültige Projekt-ID.", "Invalid project id."));
    }
    let mut list: Vec<VersionInfo> = download::get_json(&format!("{API}/project/{id}/version")).await.map_err(|e| format!("Modrinth: {e}"))?;
    list.truncate(60); // newest first; enough for the page
    Ok(list)
}

/// Modpack search. Filters are optional: no game version = all versions.
#[tauri::command]
pub async fn search_modpacks(
    query: String,
    game_version: Option<String>,
    loader: Option<String>,
    sort: String,
    offset: u32,
) -> Result<SearchResult, String> {
    let mut facets = vec![vec!["project_type:modpack".to_string()]];
    if let Some(g) = game_version.filter(|g| !g.is_empty()) {
        facets.push(vec![format!("versions:{g}")]);
    }
    if let Some(l) = loader.filter(|l| ["fabric", "quilt", "forge", "neoforge"].contains(&l.as_str())) {
        facets.push(vec![format!("categories:{l}")]);
    }
    let facets = serde_json::to_string(&facets).map_err(|e| e.to_string())?;
    let index = match sort.as_str() {
        "downloads" | "newest" | "updated" | "follows" => sort.as_str(),
        _ => "relevance",
    };
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/search"),
        &[("query", query.as_str()), ("facets", &facets), ("index", index), ("limit", "20"), ("offset", &offset.to_string())],
    )
    .map_err(|e| e.to_string())?;
    download::get_json(url.as_str()).await.map_err(|e| tr!("Modrinth-Suche fehlgeschlagen: {e}", "Modrinth search failed: {e}"))
}

#[cfg(test)]
mod live_tests {
    /// Talks to the real Modrinth API, so it only runs on request: cargo test -- --ignored
    #[test]
    #[ignore]
    fn project_page_and_modpacks_parse() {
        tauri::async_runtime::block_on(async {
            let p = super::project_page("sodium".into()).await.unwrap();
            assert_eq!(p.slug, "sodium");
            assert!(!p.gallery.is_empty() && !p.team.is_empty());
            let v = super::project_versions("sodium".into()).await.unwrap();
            assert!(!v.is_empty());
            let packs = super::search_modpacks("optimized".into(), None, Some("fabric".into()), "relevance".into(), 0).await.unwrap();
            assert!(!packs.hits.is_empty());
        });
    }
}
