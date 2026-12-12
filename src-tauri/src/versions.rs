//! Minecraft version list, fetched live from Mojang.
//!
//! Mojang publishes every game version in one JSON file (the "version manifest").
//! We download it once, keep it in memory, and hand a trimmed-down list to the UI.
//! Each entry also has the URL of that version's own JSON (needed to launch it).

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// The shape of Mojang's manifest (only the fields we need).
#[derive(Deserialize)]
struct Manifest {
    versions: Vec<GameVersion>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GameVersion {
    /// e.g. "1.21.4" or "24w14a"
    pub id: String,
    /// "release", "snapshot", "old_beta" or "old_alpha"
    #[serde(rename = "type")]
    pub kind: String,
    pub release_time: String,
    /// Where this version's JSON lives. Not sent to the UI.
    #[serde(skip_serializing)]
    pub url: String,
    #[serde(skip_serializing)]
    pub sha1: String,
}

/// In-memory cache so we only hit Mojang once per app start.
#[derive(Default)]
pub struct VersionCache(Mutex<Option<Vec<GameVersion>>>);

impl VersionCache {
    pub async fn all(&self) -> Result<Vec<GameVersion>, String> {
        let mut cached = self.0.lock().await;
        if let Some(list) = cached.as_ref() {
            return Ok(list.clone());
        }
        let manifest: Manifest = crate::download::get_json(MANIFEST_URL)
            .await
            .map_err(|e| tr!("Mojang ist nicht erreichbar (Internet?): {e}", "Mojang is not reachable (internet?): {e}"))?;
        *cached = Some(manifest.versions.clone());
        Ok(manifest.versions)
    }

    pub async fn find(&self, id: &str) -> Result<GameVersion, String> {
        self.all()
            .await?
            .into_iter()
            .find(|v| v.id == id)
            .ok_or_else(|| tr!("Minecraft-Version {id} gibt es bei Mojang nicht.", "Mojang has no Minecraft version {id}."))
    }
}

/// Tauri command: `invoke("list_game_versions")` from the UI.
/// The UI field is called `kind`, so we map it here.
#[tauri::command]
pub async fn list_game_versions(
    cache: tauri::State<'_, VersionCache>,
) -> Result<Vec<serde_json::Value>, String> {
    Ok(cache
        .all()
        .await?
        .into_iter()
        .map(|v| serde_json::json!({ "id": v.id, "kind": v.kind, "releaseTime": v.release_time }))
        .collect())
}
