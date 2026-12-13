//! "Kubiq Client": our own Fabric mod (source in `client-mod/`): Kubiq menu, HUD, zoom, toggle
//! sprint, and since 0.9.0 the license-safe performance mods bundled inside it (jar-in-jar).
//!
//! The jar is built into the launcher itself (include_bytes!), so it works offline and can't
//! be swapped by a download. Rebuild it with `gradlew build` in client-mod and copy
//! `build/libs/kubiq-client-*.jar` to `src-tauri/resources/kubiq-client.jar`.

use crate::instances::{self, Loader};
use crate::mods::{self, ModEntry};
use tauri::AppHandle;

const JAR: &[u8] = include_bytes!("../resources/kubiq-client.jar");
pub const VERSION: &str = "0.18.0";
/// The mod is compiled against exactly this Minecraft version (see client-mod/gradle.properties).
pub const GAME_VERSION: &str = "1.21.11";
/// Folder of the hidden instance behind the "Kubiq Client" page (instance.json `managed: true`).
pub const INSTANCE_ID: &str = "kubiq-client";
/// Modrinth project id of Fabric API, which the client mod needs.
const FABRIC_API: &str = "P7dR8mSH";

/// Mods that ship inside kubiq-client.jar since client 0.9.0 (jar-in-jar, see client-mod/build.gradle):
/// file name + SHA-1 of exactly the copies Kubiq used to install separately. Such a copy is
/// removed when the client is installed, because Fabric would load the bundled one anyway.
/// A different (e.g. newer) file of the same mod is left alone: Fabric then picks the newest.
const BUNDLED: &[(&str, &str)] = &[
    ("ferritecore-8.2.0-fabric.jar", "c2e2f5e008f5bc9f401dfad8ca94909917006b65"),
    ("lithium-fabric-0.21.4+mc1.21.11.jar", "203bdcb26e97b3217b045e1182651a7d7b6462ec"),
    ("BadOptimizations-3.0.1-1.21.10-11.jar", "e446f18ea34fe5ac43287fcfd612b4afa77d20c9"),
    ("dynamic-fps-3.11.6+minecraft-1.21.11-fabric.jar", "2e5ab45e69b43812491cfa34f8f7a4ce7623c233"),
    ("cloth-config-21.11.153-fabric.jar", "4c224606a963bce223db5b27edb4959ecf40d4ee"),
    ("fastquit-3.1.3+mc1.21.11.jar", "9ba127357e1fc9ff800496250fb510f70f394714"),
    ("Ksyxis-1.4.6.jar", "6de6271329e0c83e3ccc0512a0d3cfcc3e790d3f"),
    ("ScalableLux-0.1.6+fabric.c25518a-all.jar", "9df93ab6442fa374c17fab6b5181fe2c215d9d5b"),
    ("c2me-fabric-mc1.21.11-0.3.6.0.0.jar", "587f9a3d9e4591e8e1a1c3eda61ed2f7bfa5dc46"),
    ("Clumps-fabric-1.21.11-29.0.0.1.jar", "626fde9e970030cfc8cb64cd0a1abfc03d37ecc2"),
    ("e4mc-fabric-6.2.3.jar", "5420209f8560df548625f1defc24ebb94682f0fd"),
];

/// Deletes separate copies of bundled mods (see BUNDLED). Returns the removed file names.
fn remove_bundled_copies(dir: &std::path::Path) -> Vec<String> {
    let mut removed = Vec::new();
    for (name, sha1) in BUNDLED {
        for file in [name.to_string(), format!("{name}.disabled")] {
            let path = dir.join(&file);
            let Ok(bytes) = std::fs::read(&path) else { continue };
            if crate::download::sha1_hex(&bytes) == *sha1 && std::fs::remove_file(&path).is_ok() {
                removed.push(file);
            }
        }
    }
    removed
}

fn file_name() -> String {
    format!("kubiq-client-{VERSION}.jar")
}

/// Can this instance run the Kubiq Client? Returns a German reason if not.
fn supported(loader: Loader, game: &str) -> Result<(), String> {
    if loader != Loader::Fabric || game != GAME_VERSION {
        return Err(tr!("Kubiq Client gibt es bisher nur für Fabric mit Minecraft {GAME_VERSION}.", "Kubiq Client is only available for Fabric with Minecraft {GAME_VERSION} so far."));
    }
    Ok(())
}

/// Puts the Kubiq Client (and Fabric API if missing) into an instance. Older Kubiq Client
/// jars are replaced, so calling it again is also the update.
#[tauri::command]
pub async fn install_kubiq_client(app: AppHandle, instance_id: String) -> Result<(), String> {
    mods::ensure_not_running(&app, &instance_id)?;
    let instance = instances::load(&app, &instance_id)?;
    supported(instance.loader, &instance.game_version)?;

    let dir = mods::mods_dir(&app, &instance_id)?;
    if !mods::read_index(&dir).iter().any(|e| e.project_id.as_deref() == Some(FABRIC_API)) {
        mods::install_mod(app.clone(), instance_id.clone(), FABRIC_API.to_string(), None, Some(true)).await?;
    }

    let _guard = mods::LOCK.lock().await;
    let name = file_name();
    // Remove older versions (also switched-off ones) so there's never two copies.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if f.starts_with("kubiq-client-") && f != name && (f.ends_with(".jar") || f.ends_with(".jar.disabled")) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    // Runs before every start: only touch files that really differ, otherwise the changed
    // timestamps would make the cached mod check (compat.rs) run again for nothing.
    let path = dir.join(&name);
    if std::fs::read(&path).ok().as_deref() != Some(JAR) {
        std::fs::write(&path, JAR).map_err(|e| tr!("Kubiq Client konnte nicht gespeichert werden: {e}", "Could not save Kubiq Client: {e}"))?;
    }

    let removed = remove_bundled_copies(&dir);
    let mut index = mods::read_index(&dir);
    if !removed.is_empty() {
        index.retain(|e| !removed.iter().any(|r| r.trim_end_matches(".disabled") == e.file_name));
        mods::write_index(&dir, &index)?;
    }
    let listed = index.iter().filter(|e| e.file_name.starts_with("kubiq-client-")).collect::<Vec<_>>();
    if listed.len() == 1 && listed[0].file_name == name && listed[0].version_number.as_deref() == Some(VERSION) {
        return Ok(());
    }
    index.retain(|e| !e.file_name.starts_with("kubiq-client-"));
    index.push(ModEntry {
        file_name: name,
        title: "Kubiq Client".into(),
        project_id: None,
        version_id: None,
        version_number: Some(VERSION.into()),
        icon_url: None,
        sha1: None,
        dependency: false,
        cf_id: None,
    });
    mods::write_index(&dir, &index)
}

/// The Kubiq Client's instance, or None if it isn't set up yet.
#[tauri::command]
pub fn client_instance(app: AppHandle) -> Option<instances::Instance> {
    instances::load(&app, INSTANCE_ID).ok()
}

/// Creates the (still empty) Kubiq Client instance: Fabric for GAME_VERSION, ZGC, hidden in
/// the library. The UI then installs the pack mods into it, with progress.
#[tauri::command]
pub fn create_client_instance(app: AppHandle, loader_version: String) -> Result<instances::Instance, String> {
    let folder = crate::paths::instances_dir(&app)?.join(INSTANCE_ID);
    if folder.join("instance.json").exists() {
        return instances::load(&app, INSTANCE_ID);
    }
    std::fs::create_dir_all(folder.join("minecraft").join("mods")).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let instance = instances::Instance {
        id: INSTANCE_ID.into(),
        name: "Kubiq Client".into(),
        game_version: GAME_VERSION.into(),
        loader: Loader::Fabric,
        loader_version: Some(loader_version),
        created_at: now,
        last_played: None,
        playtime_secs: 0,
        mod_count: 0,
        last_check: None,
        has_cover: false,
        jvm_args: Some(crate::jvmargs::FAST_GC.into()),
        memory_mb: None,
        managed: true,
        group: None,
    };
    instances::save(&app, &instance)?;
    Ok(instance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jar_is_a_fabric_mod_for_the_right_version() {
        // The embedded jar must really be our mod, built for GAME_VERSION.
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(JAR)).unwrap();
        let mut json = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("fabric.mod.json").unwrap(), &mut json).unwrap();
        // Parse instead of matching text: Loom rewrites the file without spaces when it adds
        // the bundled jars.
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["id"], "kubiqclient");
        assert_eq!(v["version"], VERSION);
        assert!(v["depends"]["minecraft"].as_str().unwrap().contains(GAME_VERSION));
        assert!(supported(Loader::Fabric, GAME_VERSION).is_ok());
        assert!(supported(Loader::Forge, GAME_VERSION).is_err());
    }
}
