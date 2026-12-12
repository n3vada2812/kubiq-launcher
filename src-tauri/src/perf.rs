//! Performance advisor: suggests the well-known "free FPS" mods that are missing in an
//! instance, but only those that really exist for its loader + Minecraft version and that
//! don't clash with what is installed (e.g. no Sodium next to Embeddium or OptiFine).

use crate::instances::{self, Loader};
use crate::{compat, modrinth};
use serde::Serialize;
use std::collections::HashSet;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfTip {
    pub project_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    /// One sentence in plain German: what it does for you.
    pub why: String,
}

/// (Modrinth slug, mod ids that mean "already have it or an alternative", explanation)
type Tip = (&'static str, &'static [&'static str], &'static str);

const RENDERING: &[&str] = &["sodium", "embeddium", "rubidium", "optifine", "optifabric", "radiance", "nvidium"];

/// Tips that hook into OpenGL rendering. VulkanMod replaces that renderer completely, so with
/// VulkanMod these mods crash or do nothing: never suggest them there.
const OPENGL_ONLY: &[&str] = &["sodium", "embeddium", "immediatelyfast", "entityculling"];

/// Drops tips the instance already has (or has an alternative for) and, with VulkanMod, the
/// OpenGL-only ones.
fn wanted(all: Vec<Tip>, have: &HashSet<String>) -> Vec<Tip> {
    let vulkan = have.contains("vulkanmod");
    all.into_iter()
        .filter(|(slug, ids, _)| !ids.iter().any(|id| have.contains(*id)) && !(vulkan && OPENGL_ONLY.contains(slug)))
        .collect()
}

fn tips(loader: Loader) -> Vec<Tip> {
    let mut list: Vec<Tip> = Vec::new();
    match loader {
        Loader::Fabric | Loader::Quilt | Loader::NeoForge => {
            list.push(("sodium", RENDERING, crate::i18n::pick("Viel mehr FPS: zeichnet die Welt auf einem modernen Weg.", "Much more FPS: draws the world in a modern way.")));
        }
        Loader::Forge => {
            list.push(("embeddium", RENDERING, crate::i18n::pick("Viel mehr FPS: die Forge-Version von Sodium.", "Much more FPS: the Forge version of Sodium.")));
        }
        Loader::Vanilla => return list,
    }
    if matches!(loader, Loader::Fabric | Loader::Quilt) {
        list.push(("lithium", &["lithium", "canary", "radium"], crate::i18n::pick("Spiel-Logik (Mobs, Redstone, Chunks) läuft schneller.", "Game logic (mobs, redstone, chunks) runs faster.")));
    }
    list.push(("ferrite-core", &["ferritecore"], crate::i18n::pick("Braucht deutlich weniger Arbeitsspeicher.", "Needs much less memory.")));
    list.push(("modernfix", &["modernfix"], crate::i18n::pick("Startet schneller und spart Arbeitsspeicher.", "Starts faster and saves memory.")));
    list.push(("immediatelyfast", &["immediatelyfast"], crate::i18n::pick("Schnelleres Zeichnen von Text, Menüs und Schildern.", "Faster drawing of text, menus and signs.")));
    list.push(("entityculling", &["entityculling"], crate::i18n::pick("Zeichnet keine Mobs und Truhen, die hinter Wänden versteckt sind.", "Doesn't draw mobs and chests hidden behind walls.")));
    list
}

#[tauri::command]
pub async fn performance_tips(app: AppHandle, instance_id: String) -> Result<Vec<PerfTip>, String> {
    let inst = instances::load(&app, &instance_id)?;
    let dir = crate::mods::mods_dir(&app, &instance_id)?;
    let have: HashSet<String> = tokio::task::spawn_blocking(move || {
        compat::scan(&dir)
            .into_iter()
            .flat_map(|j| j.meta.own.into_iter().chain(j.meta.nested).map(|m| m.id))
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?;

    let wanted = wanted(tips(inst.loader), &have);
    // Ask Modrinth for all of them at the same time; no internet = no tips.
    let found = futures::future::join_all(wanted.iter().map(|(slug, _, _)| modrinth::best_version(slug, inst.loader, &inst.game_version))).await;
    let mut out = Vec::new();
    let mut ids = Vec::new();
    for ((_, _, why), version) in wanted.iter().zip(found) {
        if let Ok(Some(v)) = version {
            ids.push(v.project_id.clone());
            out.push(PerfTip { project_id: v.project_id, title: String::new(), icon_url: None, why: why.to_string() });
        }
    }
    for p in modrinth::projects(&ids).await.unwrap_or_default() {
        if let Some(t) = out.iter_mut().find(|t| t.project_id == p.id) {
            t.title = p.title;
            t.icon_url = p.icon_url;
        }
    }
    out.retain(|t| !t.title.is_empty());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_opengl_tips_with_vulkanmod() {
        let have: HashSet<String> = ["vulkanmod".to_string(), "lithium".to_string()].into();
        let slugs: Vec<&str> = wanted(tips(Loader::Fabric), &have).iter().map(|t| t.0).collect();
        assert!(!slugs.contains(&"sodium") && !slugs.contains(&"immediatelyfast") && !slugs.contains(&"entityculling"));
        assert!(!slugs.contains(&"lithium"));
        assert!(slugs.contains(&"ferrite-core"));
    }
}
