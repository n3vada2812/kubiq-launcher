//! "Server erstellen": turns an instance into a folder with a dedicated server that has the
//! same loader, the same mods (minus client-only ones like minimaps or shaders) and the same
//! configs. Friends with the same instance (e.g. via "Teilen") can then join.
//!
//! The EULA is NOT accepted on the player's behalf: eula.txt says false, the README explains
//! where to read it and how to accept. No tunneling: that needs an outside service.

use crate::instances::{self, Loader};
use crate::{download, forge, java, loaders, modrinth, mods, mojang, paths, settings, versions::VersionCache};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerResult {
    pub path: String,
    pub mods: usize,
    /// Mods left out because they only work in the game window (shaders, minimaps…).
    pub client_only: Vec<String>,
    /// Copied, but they look client-only (see maybe_client_only): if the server crashes with
    /// "net/minecraft/client", remove these first.
    pub maybe_client: Vec<String>,
}

fn progress(app: &AppHandle, stage: &str) {
    let _ = app.emit("server-progress", stage);
}

/// Mods whose mixins all change only client code: probably client-only, but authors often
/// forget the "environment" field AND some such mods still add blocks/items the server must
/// have. So these are only named as a warning, never left out.
fn maybe_client_only(path: &Path) -> bool {
    std::fs::File::open(path).is_ok_and(|f| crate::mixin::only_client_mixins(std::io::BufReader::new(f)))
}

/// Does this jar say it only works on the client (in the game window)?
fn client_only_jar(path: &Path) -> bool {
    let Ok(file) = std::fs::File::open(path) else { return false };
    let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(file)) else { return false };
    let mut read = |name: &str| -> Option<String> {
        let mut e = zip.by_name(name).ok()?;
        let mut s = String::new();
        e.read_to_string(&mut s).ok()?;
        Some(s)
    };
    if let Some(t) = read("fabric.mod.json") {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            return v.get("environment").and_then(|e| e.as_str()) == Some("client");
        }
    }
    if let Some(t) = read("quilt.mod.json") {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            return v.pointer("/minecraft/environment").and_then(|e| e.as_str()) == Some("client");
        }
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(t) = read(name) {
            let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            return compact.contains("clientSideOnly=true");
        }
    }
    false
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let p = e.path();
        let target = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &target)?;
        } else {
            std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
            std::fs::copy(&p, &target).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(())
}

async fn download_to(url: &str, path: &Path) -> Result<(), String> {
    download::fetch(&download::Job { url: url.to_string(), path: path.to_path_buf(), sha1: None, size: None }).await
}

/// Runs a loader installer (Java, hidden console window) inside the server folder.
async fn run_installer(java_bin: &Path, installer: &Path, args: &[&str], dir: &Path) -> Result<(), String> {
    let mut cmd = tokio::process::Command::new(java_bin);
    cmd.arg("-jar").arg(installer).args(args).current_dir(dir);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let out = cmd.output().await.map_err(|e| tr!("Installer konnte nicht starten: {e}", "The installer could not start: {e}"))?;
    if !out.status.success() {
        let tail: String = String::from_utf8_lossy(&out.stdout).lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(tr!("Der Server-Installer ist fehlgeschlagen:\n{tail}", "The server installer failed:\n{tail}"));
    }
    Ok(())
}

async fn build(app: &AppHandle, instance_id: &str, parent: &Path) -> Result<ServerResult, String> {
    let inst = instances::load(app, instance_id)?;
    let game = instances::game_dir(app, instance_id)?;
    let meta = paths::meta_dir(app)?;
    let memory = settings::load(app).memory_mb;

    // Folder "<name>-server", "-2" if it exists already. Never writes into an existing folder.
    let base = format!("{}-server", inst.id);
    let mut dir = parent.join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = parent.join(format!("{base}-{n}"));
        n += 1;
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    progress(app, &tr!("Lade Minecraft-Infos …", "Loading Minecraft info …"));
    let cache = app.state::<VersionCache>();
    let entry = cache.find(&inst.game_version).await?;
    let vanilla = mojang::load_version_json(&meta, &entry.id, &entry.url, &entry.sha1).await?;
    let component = vanilla.java_version.as_ref().map(|j| j.component.clone()).unwrap_or_else(|| "jre-legacy".into());
    progress(app, &tr!("Lade Java …", "Loading Java …"));
    let java_bin = java::ensure_runtime(&meta, &component, |_, _| {}).await?;
    // javaw.exe has no console; the server needs one to show its log and take commands.
    let console_java = java_bin.with_file_name(if cfg!(windows) { "java.exe" } else { "java" });
    let java_bin = if console_java.exists() { console_java } else { java_bin };
    let loader_version = match (&inst.loader_version, inst.loader) {
        (_, Loader::Vanilla) => String::new(),
        (Some(v), _) => v.clone(),
        (None, l) => loaders::default_version(l, &inst.game_version).await?,
    };

    // ── the server itself ──
    progress(app, &tr!("Lade den Server …", "Downloading the server …"));
    let launch: String = match inst.loader {
        Loader::Vanilla => {
            let server = vanilla.downloads.server.as_ref().ok_or_else(|| tr!("Für diese Minecraft-Version gibt es keinen offiziellen Server.", "There is no official server for this Minecraft version."))?;
            download::fetch(&download::Job { url: server.url.clone(), path: dir.join("server.jar"), sha1: server.sha1.clone(), size: None }).await?;
            "-jar server.jar nogui".into()
        }
        Loader::Fabric => {
            #[derive(serde::Deserialize)]
            struct Installer {
                version: String,
                stable: bool,
            }
            let list: Vec<Installer> = download::get_json("https://meta.fabricmc.net/v2/versions/installer").await?;
            let installer = list.iter().find(|i| i.stable).or(list.first()).ok_or_else(|| tr!("Kein Fabric-Installer gefunden.", "No Fabric installer found."))?;
            let url = format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/{}/server/jar",
                inst.game_version, loader_version, installer.version
            );
            download_to(&url, &dir.join("fabric-server-launch.jar")).await?;
            "-jar fabric-server-launch.jar nogui".into()
        }
        Loader::Quilt => {
            let versions = loaders::maven_versions("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/maven-metadata.xml").await?;
            let v = versions.last().ok_or_else(|| tr!("Kein Quilt-Installer gefunden.", "No Quilt installer found."))?;
            let installer = dir.join("quilt-installer.jar");
            download_to(&format!("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/{v}/quilt-installer-{v}.jar"), &installer).await?;
            progress(app, &tr!("Installiere Quilt-Server …", "Installing Quilt server …"));
            let install_dir = format!("--install-dir={}", dir.display());
            run_installer(&java_bin, &installer, &["install", "server", &inst.game_version, &loader_version, "--download-server", &install_dir], &dir).await?;
            let _ = std::fs::remove_file(&installer);
            "-jar quilt-server-launch.jar nogui".into()
        }
        Loader::Forge | Loader::NeoForge => {
            let installer = dir.join("installer.jar");
            download_to(&forge::installer_url(inst.loader, &loader_version), &installer).await?;
            progress(app, &tr!("Installiere den Server (kann ein paar Minuten dauern) …", "Installing the server (can take a few minutes) …"));
            run_installer(&java_bin, &installer, &["--installServer"], &dir).await?;
            let _ = std::fs::remove_file(&installer);
            let _ = std::fs::remove_file(dir.join("installer.jar.log"));
            if dir.join("run.bat").exists() {
                // Modern Forge/NeoForge: their run.bat reads JVM options from user_jvm_args.txt.
                String::new()
            } else {
                // Old Forge (≤ 1.16): a forge-*.jar to start directly.
                let jar = std::fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .find(|n| n.starts_with("forge-") && n.ends_with(".jar") && !n.contains("installer"))
                    .ok_or_else(|| tr!("Der Forge-Server wurde nicht gefunden.", "The Forge server was not found."))?;
                format!("-jar {jar} nogui")
            }
        }
    };

    // ── mods (without client-only ones) and configs ──
    progress(app, &tr!("Kopiere Mods und Configs …", "Copying mods and configs …"));
    let mods_src = mods::mods_dir(app, instance_id)?;
    // Recognize jars Kubiq doesn't know yet (dropped in by hand, from other launchers), so
    // Modrinth's "runs on the server?" answer below covers them too. Offline: just skipped.
    {
        let _guard = mods::LOCK.lock().await;
        let _ = mods::identify(&mods_src).await;
    }
    let index = mods::read_index(&mods_src);
    let ids: Vec<String> = index.iter().filter_map(|e| e.project_id.clone()).collect();
    let server_side: std::collections::HashMap<String, Option<String>> =
        modrinth::projects(&ids).await.unwrap_or_default().into_iter().map(|p| (p.id, p.server_side)).collect();
    let mut copied = 0;
    let mut client_only = Vec::new();
    let mut maybe_client = Vec::new();
    if inst.loader != Loader::Vanilla {
        std::fs::create_dir_all(dir.join("mods")).map_err(|e| e.to_string())?;
        for m in mods::list(&mods_src).into_iter().filter(|m| m.enabled) {
            let src = mods_src.join(&m.entry.file_name);
            let unsupported = m.entry.project_id.as_ref().and_then(|p| server_side.get(p)).and_then(|s| s.as_deref()) == Some("unsupported");
            if unsupported || client_only_jar(&src) {
                client_only.push(m.entry.title.clone());
                continue;
            }
            let known_server_ok = m.entry.project_id.as_ref().and_then(|p| server_side.get(p)).and_then(|s| s.as_deref()).is_some_and(|s| s == "required" || s == "optional");
            if !known_server_ok && maybe_client_only(&src) {
                maybe_client.push(m.entry.title.clone());
            }
            std::fs::copy(&src, dir.join("mods").join(&m.entry.file_name)).map_err(|e| e.to_string())?;
            copied += 1;
        }
    }
    for d in ["config", "defaultconfigs", "kubejs"] {
        copy_dir(&game.join(d), &dir.join(d))?;
    }

    // ── start script, EULA, README ──
    let java = java_bin.display().to_string();
    let xmx = format!("-Xmx{memory}M");
    let start = if launch.is_empty() {
        std::fs::write(dir.join("user_jvm_args.txt"), format!("# Von Kubiq: so viel RAM darf der Server nutzen\n{xmx}\n")).map_err(|e| e.to_string())?;
        format!("@echo off\r\nrem Startet den Server. Java kommt aus Kubiq; auf einem anderen PC einfach \"java\" verwenden.\r\nset \"PATH={}\\;%PATH%\"\r\ncall run.bat nogui\r\npause\r\n", java_bin.parent().map(|p| p.display().to_string()).unwrap_or_default())
    } else {
        format!("@echo off\r\nrem Startet den Server. Java kommt aus Kubiq; auf einem anderen PC einfach \"java\" verwenden.\r\n\"{java}\" {xmx} {launch}\r\npause\r\n")
    };
    std::fs::write(dir.join("start.bat"), start).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("eula.txt"),
        "# Bevor der Server startet, musst DU die Minecraft-EULA lesen und zustimmen:\n# https://aka.ms/MinecraftEULA\n# Wenn du zustimmst, ändere die nächste Zeile auf eula=true\neula=false\n",
    )
    .map_err(|e| e.to_string())?;
    if !dir.join("server.properties").exists() {
        std::fs::write(dir.join("server.properties"), format!("motd={}\n", inst.name.replace('\n', " "))).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        dir.join("LIES-MICH.txt"),
        format!(
            "Server für „{}“ (Minecraft {}), erstellt mit Kubiq.\r\n\r\n\
             1. eula.txt öffnen, die EULA lesen und bei Zustimmung eula=true eintragen.\r\n\
             2. start.bat doppelklicken.\r\n\
             3. Freunde im selben WLAN verbinden sich mit deiner lokalen IP (ipconfig → IPv4-Adresse).\r\n   \
             Über das Internet: Port 25565 im Router freigeben oder einen Tunnel-Dienst nutzen.\r\n\
             4. Deine Freunde brauchen die gleichen Mods: schick ihnen das Modpack (Kubiq → Teilen).\r\n\r\n\
             Weggelassen, weil nur im Spielfenster nötig: {}\r\n{}",
            inst.name,
            inst.game_version,
            if client_only.is_empty() { "nichts".to_string() } else { client_only.join(", ") },
            if maybe_client.is_empty() {
                String::new()
            } else {
                format!("Sehen nach reinen Client-Mods aus, sind aber dabei: {}\r\nStürzt der Server mit \"net/minecraft/client\" ab, nimm diese zuerst aus dem mods-Ordner.\r\n", maybe_client.join(", "))
            }
        ),
    )
    .map_err(|e| e.to_string())?;

    Ok(ServerResult { path: dir.display().to_string(), mods: copied, client_only, maybe_client })
}

/// Tauri command: asks where to put the server, then builds it. None = dialog cancelled.
#[tauri::command]
pub async fn build_server(app: AppHandle, instance_id: String) -> Result<Option<ServerResult>, String> {
    let picked = app.dialog().file().set_title(tr!("Wohin soll der Server?", "Where should the server go?")).blocking_pick_folder();
    let Some(parent): Option<PathBuf> = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    build(&app, &instance_id, &parent).await.map(Some)
}
