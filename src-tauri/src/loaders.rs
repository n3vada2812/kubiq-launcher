//! Mod loaders: which versions exist, and how to get their version JSON.
//!
//! - Fabric and Quilt publish a ready-made version JSON ("profile") per game + loader version.
//! - Forge and NeoForge only publish an installer – see `forge.rs`.

use crate::download;
use crate::instances::Loader;
use crate::mojang::PartialVersion;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    /// What we store and download, e.g. "0.16.9" (Fabric) or "1.20.1-47.3.0" (Forge).
    pub id: String,
    /// What the UI shows, e.g. "47.3.0".
    pub label: String,
    /// Stable / recommended by the loader's developers.
    pub recommended: bool,
}

/// Turns "1.20.1-47.3.10" into [1, 20, 1, 47, 3, 10] so versions sort like numbers, not text.
fn version_key(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect()
}

fn sort_newest_first(list: &mut [LoaderVersion]) {
    list.sort_by(|a, b| version_key(&b.id).cmp(&version_key(&a.id)));
}

/// All <version> entries of a Maven repository's metadata file.
pub async fn maven_versions(url: &str) -> Result<Vec<String>, String> {
    let text = download::client()
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| download::net_error(&e))?
        .text()
        .await
        .map_err(|e| download::net_error(&e))?;
    Ok(text
        .split("<version>")
        .skip(1)
        .filter_map(|part| part.split("</version>").next())
        .map(str::to_string)
        .collect())
}

#[derive(Deserialize)]
struct FabricEntry {
    loader: FabricLoader,
}

#[derive(Deserialize)]
struct FabricLoader {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}

fn fabric_like_meta(loader: Loader) -> &'static str {
    if loader == Loader::Quilt { "https://meta.quiltmc.org/v3" } else { "https://meta.fabricmc.net/v2" }
}

/// NeoForge numbers its versions after the game version: Minecraft 1.21.1 → NeoForge 21.1.x.
fn neoforge_prefix(game: &str) -> String {
    match game.strip_prefix("1.") {
        Some(rest) => {
            let mut parts = rest.split('.');
            let minor = parts.next().unwrap_or("0");
            let patch = parts.next().unwrap_or("0");
            format!("{minor}.{patch}.")
        }
        // Newer game versions like "26.1" are used as-is.
        None => format!("{game}."),
    }
}

pub async fn list(loader: Loader, game: &str) -> Result<Vec<LoaderVersion>, String> {
    let mut list = match loader {
        Loader::Vanilla => Vec::new(),
        Loader::Fabric | Loader::Quilt => {
            let url = format!("{}/versions/loader/{game}", fabric_like_meta(loader));
            let entries: Vec<FabricEntry> = download::get_json(&url).await?;
            entries
                .into_iter()
                .map(|e| {
                    let v = e.loader.version;
                    // Quilt has no "stable" flag; betas are marked in the version name.
                    let recommended = e.loader.stable.unwrap_or(!v.contains("beta") && !v.contains("pre"));
                    LoaderVersion { label: v.clone(), id: v, recommended }
                })
                .collect()
        }
        Loader::Forge => {
            let all = maven_versions("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml").await?;
            #[derive(Deserialize)]
            struct Promotions {
                promos: std::collections::HashMap<String, String>,
            }
            let promos: Option<Promotions> =
                download::get_json("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").await.ok();
            let recommended = promos.and_then(|p| p.promos.get(&format!("{game}-recommended")).cloned());
            let prefix = format!("{game}-");
            all.into_iter()
                .filter(|v| v.starts_with(&prefix))
                .map(|v| {
                    // "1.7.10-10.13.4.1614-1.7.10" → "10.13.4.1614"
                    let label = v[prefix.len()..].split('-').next().unwrap_or(&v).to_string();
                    LoaderVersion { recommended: recommended.as_deref() == Some(label.as_str()), label, id: v }
                })
                .collect()
        }
        Loader::NeoForge => {
            let all = maven_versions("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml").await?;
            let prefix = neoforge_prefix(game);
            all.into_iter()
                .filter(|v| v.starts_with(&prefix))
                .map(|v| LoaderVersion { label: v.clone(), recommended: !v.contains("beta"), id: v })
                .collect()
        }
    };
    sort_newest_first(&mut list);
    // If nothing is marked recommended (e.g. Forge without a promotion), the newest counts.
    if !list.iter().any(|v| v.recommended) {
        if let Some(first) = list.first_mut() {
            first.recommended = true;
        }
    }
    Ok(list)
}

/// The version to use when none was picked: the newest recommended one.
pub async fn default_version(loader: Loader, game: &str) -> Result<String, String> {
    list(loader, game)
        .await?
        .into_iter()
        .find(|v| v.recommended)
        .map(|v| v.id)
        .ok_or_else(|| tr!("{} gibt es für Minecraft {game} nicht.", "{} is not available for Minecraft {game}.", loader.label()))
}

/// Kubiq stores Forge versions like Forge's own download server does ("1.20.1-47.4.0").
/// Modpacks and other launchers only say "47.4.0". This finds the full name.
pub async fn forge_full_version(game: &str, short: &str) -> String {
    if short.starts_with(&format!("{game}-")) {
        return short.to_string();
    }
    list(Loader::Forge, game)
        .await
        .ok()
        .and_then(|l| l.into_iter().find(|v| v.label == short).map(|v| v.id))
        .unwrap_or_else(|| format!("{game}-{short}"))
}

/// The other way round: "1.20.1-47.4.0" → "47.4.0" (for .mrpack export).
pub fn forge_short_version(game: &str, full: &str) -> String {
    full.strip_prefix(&format!("{game}-")).unwrap_or(full).split('-').next().unwrap_or(full).to_string()
}

/// Fabric/Quilt: downloads (once) and reads the loader's version JSON.
pub async fn fabric_like_profile(meta: &Path, loader: Loader, game: &str, version: &str) -> Result<PartialVersion, String> {
    let name = if loader == Loader::Quilt { "quilt" } else { "fabric" };
    let path = meta.join("loaders").join(format!("{name}-{game}-{version}.json"));
    let url = format!("{}/versions/loader/{game}/{version}/profile/json", fabric_like_meta(loader));
    let bytes = download::cached_bytes(&url, &path, None)
        .await
        .map_err(|e| tr!("{} {version} für {game} nicht gefunden: {e}", "{} {version} for {game} not found: {e}", loader.label()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{} Profil unlesbar: {e}", loader.label()))
}

/// Tauri command for the "Neue Instanz" dialog.
#[tauri::command]
pub async fn list_loader_versions(loader: Loader, game_version: String) -> Result<Vec<LoaderVersion>, String> {
    list(loader, &game_version).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_numbers() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.");
    }

    #[test]
    fn sorts_like_numbers() {
        let mut l = ["47.3.9", "47.3.10", "47.2.20"]
            .map(|v| LoaderVersion { id: v.into(), label: v.into(), recommended: false })
            .to_vec();
        sort_newest_first(&mut l);
        let ids: Vec<&str> = l.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["47.3.10", "47.3.9", "47.2.20"]);
    }
}
