//! Forge and NeoForge.
//!
//! Unlike Fabric, these only ship an *installer* jar. Inside it:
//! - `install_profile.json` – what to download and which tools ("processors") to run
//! - `version.json`         – the loader's version JSON (like Fabric's profile)
//! - `maven/...`            – some library files bundled directly
//!
//! The processors are small Java programs that patch the game jar for Forge
//! (deobfuscate, apply binary patches, ...). We run them exactly like the official installer.
//!
//! Old Forge (1.12.2 and earlier) is simpler: the profile contains `versionInfo` (the version JSON)
//! and `install.filePath` (the Forge jar to copy into the libraries folder). No processors.

use crate::download::{self, Job};
use crate::instances::Loader;
use crate::mojang::{self, Library, PartialVersion};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn installer_url(loader: Loader, version: &str) -> String {
    match loader {
        Loader::NeoForge => format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar"
        ),
        _ => format!(
            "https://maven.minecraftforge.net/net/minecraftforge/forge/{version}/forge-{version}-installer.jar"
        ),
    }
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    zip::ZipArchive::new(file).map_err(|e| tr!("{} ist kein gültiges Archiv: {e}", "{} is not a valid archive: {e}", path.display()))
}

fn read_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Vec<u8>, String> {
    let mut entry = zip.by_name(name.trim_start_matches('/')).map_err(|_| format!("{name} fehlt im Installer"))?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn lib_path(lib_dir: &Path, coord: &str) -> Result<PathBuf, String> {
    mojang::maven_path(coord).map(|p| lib_dir.join(p)).ok_or_else(|| tr!("Ungültiger Bibliotheksname: {coord}", "Invalid library name: {coord}"))
}

/// Copies every `maven/...` file bundled in the installer into our libraries folder.
fn extract_bundled_libraries(zip: &mut zip::ZipArchive<std::fs::File>, lib_dir: &Path) -> Result<(), String> {
    let names: Vec<String> = zip.file_names().filter(|n| n.starts_with("maven/") && !n.ends_with('/')).map(String::from).collect();
    for name in names {
        let target = lib_dir.join(&name["maven/".len()..]);
        if !target.exists() {
            let bytes = read_entry(zip, &name)?;
            write_file(&target, &bytes)?;
        }
    }
    Ok(())
}

/// The "Main-Class" written in a jar's manifest.
fn main_class(jar: &Path) -> Result<String, String> {
    let mut zip = open_zip(jar)?;
    let manifest = String::from_utf8_lossy(&read_entry(&mut zip, "META-INF/MANIFEST.MF")?).into_owned();
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("Main-Class:"))
        .map(|s| s.trim().to_string())
        .ok_or_else(|| tr!("{} hat keine Main-Class", "{} has no Main-Class", jar.display()))
}

/// Resolves one processor argument:
/// `{KEY}` → value from the profile's data, `[group:artifact:version]` → library path, otherwise as-is.
fn resolve_arg(arg: &str, data: &HashMap<String, String>, lib_dir: &Path) -> Result<String, String> {
    if let Some(key) = arg.strip_prefix('{').and_then(|a| a.strip_suffix('}')) {
        return data.get(key).cloned().ok_or_else(|| format!("Installer-Wert {key} fehlt"));
    }
    if let Some(coord) = arg.strip_prefix('[').and_then(|a| a.strip_suffix(']')) {
        return Ok(lib_path(lib_dir, coord)?.to_string_lossy().into_owned());
    }
    Ok(arg.to_string())
}

/// Skips a processor whose output files already exist with the right checksum.
fn outputs_ok(processor: &Value, data: &HashMap<String, String>, lib_dir: &Path) -> bool {
    let Some(outputs) = processor.get("outputs").and_then(Value::as_object) else { return false };
    if outputs.is_empty() {
        return false;
    }
    outputs.iter().all(|(file, sha)| {
        let (Ok(file), Some(Ok(sha))) = (resolve_arg(file, data, lib_dir), sha.as_str().map(|s| resolve_arg(s, data, lib_dir))) else {
            return false;
        };
        let sha = sha.trim_matches('\'');
        std::fs::read(&file).is_ok_and(|bytes| download::sha1_hex(&bytes).eq_ignore_ascii_case(sha))
    })
}

async fn run_processor(processor: &Value, data: &HashMap<String, String>, lib_dir: &Path, java: &Path) -> Result<(), String> {
    let jar_coord = processor["jar"].as_str().ok_or("Processor ohne jar")?;
    let jar = lib_path(lib_dir, jar_coord)?;
    let mut classpath = vec![jar.clone()];
    for coord in processor["classpath"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        classpath.push(lib_path(lib_dir, coord)?);
    }
    let sep = if cfg!(windows) { ";" } else { ":" };
    let cp = classpath.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep);
    let args = processor["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|a| resolve_arg(a, data, lib_dir))
        .collect::<Result<Vec<_>, _>>()?;

    let mut command = tokio::process::Command::new(java);
    command.arg("-cp").arg(cp).arg(main_class(&jar)?).args(&args);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no black console popping up
    let output = command.output().await.map_err(|e| tr!("Java konnte nicht gestartet werden: {e}", "Java could not be started: {e}"))?;
    if !output.status.success() {
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        let tail: Vec<&str> = text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
        let tool = jar_coord.split(':').nth(1).unwrap_or(jar_coord);
        return Err(tr!("Installationsschritt {tool} ist fehlgeschlagen:\n{}", "Install step {tool} failed:\n{}", tail.join("\n")));
    }
    Ok(())
}

/// Installs Forge/NeoForge `version` (once) and returns its version JSON.
/// Needs the vanilla game jar already downloaded (`client_jar`) and a Java runtime (`java`, the javaw path).
pub async fn install(
    meta: &Path,
    java: &Path,
    client_jar: &Path,
    loader: Loader,
    game: &str,
    version: &str,
    on_progress: &(dyn Fn(&str, u64, u64) + Sync),
) -> Result<PartialVersion, String> {
    let label = loader.label();
    let dir = meta.join("loaders").join(format!("{}-{version}", label.to_lowercase()));
    let done = dir.join("version.json");
    if let Ok(bytes) = std::fs::read(&done) {
        return serde_json::from_slice(&bytes).map_err(|e| format!("{label}-Profil unlesbar: {e}"));
    }

    on_progress(&tr!("Lade {label}-Installer …", "Loading {label} installer …"), 0, 0);
    let installer = dir.join("installer.jar");
    if !installer.exists() {
        download::fetch(&Job { url: installer_url(loader, version), path: installer.clone(), sha1: None, size: None })
            .await
            .map_err(|e| tr!("{label} {version} konnte nicht geladen werden: {e}", "Could not download {label} {version}: {e}"))?;
    }

    let lib_dir = meta.join("libraries");
    let mut zip = open_zip(&installer)?;
    let profile: Value = serde_json::from_slice(&read_entry(&mut zip, "install_profile.json")?)
        .map_err(|e| format!("install_profile.json unlesbar: {e}"))?;
    extract_bundled_libraries(&mut zip, &lib_dir)?;

    // ── Old Forge (≤ 1.12.2) ──
    if let Some(info) = profile.get("versionInfo") {
        let file_path = profile["install"]["filePath"].as_str().ok_or("install.filePath fehlt")?;
        let coord = profile["install"]["path"].as_str().ok_or("install.path fehlt")?;
        let target = lib_path(&lib_dir, coord)?;
        if !target.exists() {
            write_file(&target, &read_entry(&mut zip, file_path)?)?;
        }
        let json = serde_json::to_vec_pretty(info).map_err(|e| e.to_string())?;
        write_file(&done, &json)?;
        return serde_json::from_value(info.clone()).map_err(|e| format!("{label}-Profil unlesbar: {e}"));
    }

    // ── Modern Forge / NeoForge ──
    let version_json = read_entry(&mut zip, profile["json"].as_str().unwrap_or("/version.json"))?;

    // Libraries the processors need.
    let tool_libs: Vec<Library> = serde_json::from_value(profile["libraries"].clone()).unwrap_or_default();
    let tools = mojang::resolve_library_list(&tool_libs, meta);
    download::fetch_all(tools.jobs, |d, t| on_progress(&tr!("Lade {label}-Werkzeuge …", "Loading {label} tools …"), d, t)).await?;

    // Values the processors refer to as {KEY}.
    let data_dir = dir.join("data");
    let mut data: HashMap<String, String> = HashMap::from([
        ("SIDE".into(), "client".into()),
        ("MINECRAFT_JAR".into(), client_jar.to_string_lossy().into_owned()),
        ("MINECRAFT_VERSION".into(), game.to_string()),
        ("ROOT".into(), meta.to_string_lossy().into_owned()),
        ("INSTALLER".into(), installer.to_string_lossy().into_owned()),
        ("LIBRARY_DIR".into(), lib_dir.to_string_lossy().into_owned()),
    ]);
    for (key, value) in profile["data"].as_object().into_iter().flatten() {
        let Some(raw) = value["client"].as_str() else { continue };
        let resolved = if let Some(coord) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            lib_path(&lib_dir, coord)?.to_string_lossy().into_owned()
        } else if let Some(literal) = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
            literal.to_string()
        } else if raw.starts_with('/') {
            // A file inside the installer, e.g. "/data/client.lzma" – unpack it.
            let target = data_dir.join(raw.trim_start_matches('/'));
            write_file(&target, &read_entry(&mut zip, raw)?)?;
            target.to_string_lossy().into_owned()
        } else {
            raw.to_string()
        };
        data.insert(key.clone(), resolved);
    }
    drop(zip);

    // Run the processors meant for the client.
    let java_console = java.with_file_name(if cfg!(windows) { "java.exe" } else { "java" });
    let processors: Vec<&Value> = profile["processors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| match p.get("sides").and_then(Value::as_array) {
            Some(sides) => sides.iter().any(|s| s.as_str() == Some("client")),
            None => true,
        })
        .collect();
    let total = processors.len() as u64;
    for (i, processor) in processors.iter().enumerate() {
        on_progress(&tr!("Installiere {label} ({}/{total}) …", "Installing {label} ({}/{total}) …", i + 1), i as u64, total);
        if outputs_ok(processor, &data, &lib_dir) {
            continue;
        }
        run_processor(processor, &data, &lib_dir, &java_console).await?;
    }

    write_file(&done, &version_json)?;
    let _ = std::fs::remove_dir_all(&data_dir);
    serde_json::from_slice(&version_json).map_err(|e| format!("{label}-Profil unlesbar: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_processor_args() {
        let data = HashMap::from([("SIDE".to_string(), "client".to_string())]);
        let lib = Path::new("L");
        assert_eq!(resolve_arg("{SIDE}", &data, lib).unwrap(), "client");
        assert_eq!(resolve_arg("--flag", &data, lib).unwrap(), "--flag");
        assert!(resolve_arg("[a.b:c:1]", &data, lib).unwrap().ends_with("c-1.jar"));
        assert!(resolve_arg("{MISSING}", &data, lib).is_err());
    }
}
