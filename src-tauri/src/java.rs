//! Java runtimes, downloaded from Mojang.
//!
//! Every Minecraft version names the Java it wants (e.g. "java-runtime-delta" = Java 21).
//! Mojang hosts these runtimes file by file, so players never have to install Java themselves.

use crate::download::{self, Job};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const ALL_RUNTIMES_URL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Deserialize)]
struct RuntimeEntry {
    manifest: ManifestRef,
}

#[derive(Deserialize)]
struct ManifestRef {
    url: String,
    sha1: String,
}

#[derive(Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeFile>,
}

#[derive(Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    downloads: Option<RuntimeDownloads>,
}

#[derive(Deserialize)]
struct RuntimeDownloads {
    raw: RawDownload,
}

#[derive(Deserialize)]
struct RawDownload {
    url: String,
    sha1: String,
    size: u64,
}

/// Mojang's name for this platform in the runtime list.
fn platform() -> Result<&'static str, String> {
    let arch = std::env::consts::ARCH;
    Ok(match (std::env::consts::OS, arch) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        ("linux", "x86") => "linux-i386",
        ("linux", _) => "linux",
        (os, _) => return Err(tr!("Betriebssystem {os} wird nicht unterstützt.", "Operating system {os} is not supported.")),
    })
}

/// The program that starts Java. `javaw.exe` on Windows = no extra black console window.
fn java_binary(dir: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        dir.join("bin").join("javaw.exe")
    } else if cfg!(target_os = "macos") {
        dir.join("jre.bundle/Contents/Home/bin/java")
    } else {
        dir.join("bin").join("java")
    }
}

/// Makes sure the runtime `component` is installed and returns the path to its java executable.
/// `on_progress(done, total)` reports file downloads.
pub async fn ensure_runtime(meta: &Path, component: &str, on_progress: impl Fn(u64, u64)) -> Result<PathBuf, String> {
    let dir = meta.join("java").join(component);
    let marker = dir.join(".complete");
    let binary = java_binary(&dir);
    if marker.exists() && binary.exists() {
        return Ok(binary);
    }

    let all: HashMap<String, HashMap<String, Vec<RuntimeEntry>>> = download::get_json(ALL_RUNTIMES_URL).await?;
    let platform = platform()?;
    let entry = all
        .get(platform)
        .and_then(|p| p.get(component))
        .and_then(|list| list.first())
        .ok_or_else(|| tr!("Mojang hat kein Java \"{component}\" für {platform}.", "Mojang has no Java \"{component}\" for {platform}."))?;

    let manifest_path = meta.join("java").join(format!("{component}.json"));
    let bytes = download::cached_bytes(&entry.manifest.url, &manifest_path, Some(&entry.manifest.sha1)).await?;
    let manifest: RuntimeManifest = serde_json::from_slice(&bytes).map_err(|e| format!("Java-Liste unlesbar: {e}"))?;

    let jobs: Vec<Job> = manifest
        .files
        .iter()
        .filter(|(_, f)| f.kind == "file")
        .filter_map(|(path, f)| {
            let raw = &f.downloads.as_ref()?.raw;
            Some(Job { url: raw.url.clone(), path: dir.join(path), sha1: Some(raw.sha1.clone()), size: Some(raw.size) })
        })
        .collect();
    download::fetch_all(jobs, on_progress).await?;

    // On Linux/macOS the java binary must be marked as executable.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755));
    }

    if !binary.exists() {
        return Err(tr!("Java wurde geladen, aber {} fehlt.", "Java was downloaded, but {} is missing.", binary.display()));
    }
    std::fs::write(&marker, b"ok").map_err(|e| e.to_string())?;
    Ok(binary)
}

/// Mojang's Java runtimes ship without the default class archive (bin/server/classes.jsa) that
/// normal JDKs have. Without it Java can't share classes between starts at all, so we create it
/// once per runtime: one archive for normal GCs and one for ZGC ("nocoops"), ~1 s each.
/// Java then maps these core classes at start instead of loading and verifying them one by one.
pub async fn ensure_class_archive(java_bin: &Path) -> bool {
    let Some(bin) = java_bin.parent() else { return false };
    let server = bin.join("server");
    if server.join("classes.jsa").exists() && server.join("classes_nocoops.jsa").exists() {
        return true;
    }
    let java = bin.join(if cfg!(windows) { "java.exe" } else { "java" });
    for extra in [&[][..], &["-XX:+UseZGC"][..]] {
        let mut cmd = tokio::process::Command::new(&java);
        cmd.args(extra).arg("-Xshare:dump").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        if !cmd.status().await.is_ok_and(|s| s.success()) {
            return false;
        }
    }
    server.join("classes.jsa").exists()
}
