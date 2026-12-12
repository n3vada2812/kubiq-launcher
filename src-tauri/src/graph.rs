//! Which mod needs which: the dependency graph of an instance's mods. Used by
//! - the crash search (its step-by-step logic lives in the UI, CrashSearch.svelte): when a mod is switched off for a
//!   test, everything that needs it must go off too, or the test crashes for the wrong reason;
//! - the "Abhängigkeiten" view, which draws this graph.

use crate::compat;
use crate::modmeta::DepKind;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GraphMod {
    pub file_name: String,
    pub name: String,
    pub enabled: bool,
    /// Mod ids this jar provides (its own + bundled jar-in-jar mods + "provides").
    pub ids: Vec<String>,
    /// File names of other jars in this folder that this one needs to start.
    pub requires: Vec<String>,
    /// File names of other jars this one says it breaks or conflicts with.
    pub conflicts: Vec<String>,
}

pub fn build(jars: &[compat::JarInfo]) -> Vec<GraphMod> {
    // id → file that provides it. If two jars provide the same id, the enabled one wins.
    // id → (file, version). The version is needed so "breaks sodium < 0.6" only counts
    // when the installed Sodium really is older.
    let mut owner: HashMap<String, (&str, Option<&str>)> = HashMap::new();
    for j in jars.iter().filter(|j| !j.enabled).chain(jars.iter().filter(|j| j.enabled)) {
        for m in j.meta.own.iter().chain(&j.meta.nested) {
            owner.insert(m.id.clone(), (&j.file_name, m.version.as_deref()));
            for p in &m.provides {
                owner.insert(p.clone(), (&j.file_name, m.version.as_deref()));
            }
        }
    }
    jars.iter()
        .map(|j| {
            let mut ids: Vec<String> = Vec::new();
            let mut requires = HashSet::new();
            let mut conflicts = HashSet::new();
            for m in j.meta.own.iter().chain(&j.meta.nested) {
                ids.push(m.id.clone());
                ids.extend(m.provides.iter().cloned());
            }
            // Only the jar's own descriptions count for its needs: bundled mods' needs are
            // usually satisfied inside the jar itself.
            for m in &j.meta.own {
                for d in &m.deps {
                    let Some(&(file, version)) = owner.get(&d.id) else { continue }; // "minecraft", "java", missing mods
                    if file == j.file_name {
                        continue;
                    }
                    match d.kind {
                        DepKind::Required => {
                            requires.insert(file.to_string());
                        }
                        DepKind::Breaks | DepKind::Conflicts if compat::req_matches(&d.req, version) => {
                            conflicts.insert(file.to_string());
                        }
                        _ => {}
                    }
                }
            }
            ids.sort();
            ids.dedup();
            let name = j.meta.own.first().map(|m| m.name.clone()).unwrap_or_else(|| j.file_name.trim_end_matches(".jar").to_string());
            GraphMod {
                file_name: j.file_name.clone(),
                name,
                enabled: j.enabled,
                ids,
                requires: requires.into_iter().collect(),
                conflicts: conflicts.into_iter().collect(),
            }
        })
        .collect()
}

/// Tauri command: the graph of all mods (switched-off ones included).
#[tauri::command]
pub async fn mod_graph(app: AppHandle, instance_id: String) -> Result<Vec<GraphMod>, String> {
    let dir = crate::mods::mods_dir(&app, &instance_id)?;
    tokio::task::spawn_blocking(move || build(&compat::scan(&dir))).await.map_err(|e| e.to_string())
}

/// Tauri command: switches exactly these mods on and every other one off (crash search).
#[tauri::command]
pub async fn set_enabled_set(app: AppHandle, instance_id: String, enabled: Vec<String>) -> Result<(), String> {
    crate::mods::ensure_not_running(&app, &instance_id)?;
    let _guard = crate::mods::LOCK.lock().await;
    let dir = crate::mods::mods_dir(&app, &instance_id)?;
    let want: HashSet<&str> = enabled.iter().map(String::as_str).collect();
    for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (base, on) = match name.strip_suffix(".disabled") {
            Some(b) => (b.to_string(), false),
            None => (name.clone(), true),
        };
        if !base.ends_with(".jar") {
            continue;
        }
        let should = want.contains(base.as_str());
        if should != on {
            let to = if should { dir.join(&base) } else { dir.join(format!("{base}.disabled")) };
            std::fs::rename(entry.path(), to).map_err(|e| format!("{base}: {e}"))?;
        }
    }
    Ok(())
}

/// Tauri command: start of a crash search. Saves the current state as a snapshot, so the
/// search can always be undone, whatever happens in between.
#[tauri::command]
pub async fn begin_crash_search(app: AppHandle, instance_id: String) -> Result<(), String> {
    crate::mods::ensure_not_running(&app, &instance_id)?;
    crate::snapshots::take_async(&app, &instance_id, &tr!("Vor der Crash-Suche", "Before the crash search"), false, true).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modmeta::{Dep, JarMeta, Kind, ModMeta, Req};

    fn meta(id: &str, deps: Vec<Dep>) -> ModMeta {
        ModMeta { kind: Kind::Fabric, id: id.into(), name: id.into(), version: None, deps, provides: vec![], server_only: false, info: Default::default() }
    }

    #[test]
    fn links_jars_through_ids() {
        let dep = |id: &str, kind| Dep { id: id.into(), kind, req: Req::Any };
        let jars = vec![
            compat::JarInfo { file_name: "api.jar".into(), enabled: true, meta: JarMeta { own: vec![meta("fabric-api", vec![])], nested: vec![meta("fabric-rendering-v1", vec![])], ..Default::default() } },
            compat::JarInfo { file_name: "sodium.jar".into(), enabled: true, meta: JarMeta { own: vec![meta("sodium", vec![dep("fabric-rendering-v1", DepKind::Required), dep("minecraft", DepKind::Required)])], ..Default::default() } },
            compat::JarInfo { file_name: "radiance.jar".into(), enabled: true, meta: JarMeta { own: vec![meta("radiance", vec![dep("sodium", DepKind::Breaks)])], ..Default::default() } },
        ];
        let g = build(&jars);
        let sodium = g.iter().find(|m| m.file_name == "sodium.jar").unwrap();
        assert_eq!(sodium.requires, vec!["api.jar".to_string()]);
        let radiance = g.iter().find(|m| m.file_name == "radiance.jar").unwrap();
        assert_eq!(radiance.conflicts, vec!["sodium.jar".to_string()]);
    }
}
