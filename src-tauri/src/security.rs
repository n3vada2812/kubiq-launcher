//! Security check for mods. NOT a full virus scanner – it looks for the traces of the known
//! Minecraft mod malware families and for things that have no business inside a mod:
//!
//! - danger: class names / texts of "fractureiser" (2023, spread via hacked CurseForge and
//!   Bukkit accounts) and "Skyrage". Such a jar must not run.
//! - warn:   Windows programs or scripts (.exe, .bat, .ps1 …) hidden inside the jar.
//! - info:   the file is not on Modrinth, so nobody has checked it there.
//!
//! Plus the files fractureiser leaves on an infected PC. Results are cached per file
//! (by SHA-1), so after the first run only new or changed mods are opened.

use crate::{download, modrinth, paths};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Danger,
    Warn,
    Info,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub file_name: String,
    pub level: Level,
    pub text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityReport {
    pub scanned: usize,
    pub findings: Vec<Finding>,
    /// Traces of malware on the PC itself (outside of Minecraft).
    pub system: Vec<String>,
}

/// Byte patterns inside class files and what they mean.
const MARKERS: [(&[u8], &str, &str); 5] = [
    (b"dev/neko/nekoclient", "fractureiser (Stufe 3): stiehlt Passwörter, Discord- und Minecraft-Logins", "fractureiser (stage 3): steals passwords, Discord and Minecraft logins"),
    (b"dev/neko/nekoinjector", "fractureiser: infiziert andere Mods auf dem PC", "fractureiser: infects other mods on the PC"),
    (b"85.217.144.130", "fractureiser (Stufe 0): lädt Schadcode aus dem Internet nach", "fractureiser (stage 0): downloads malicious code from the internet"),
    (b"files-8ie.pages.dev", "fractureiser: lädt Schadcode aus dem Internet nach", "fractureiser: downloads malicious code from the internet"),
    (b"skyrage", "Skyrage: Schadsoftware, die sich im System festsetzt", "Skyrage: malware that settles in the system"),
];

/// File types that are programs or scripts on Windows.
const PROGRAMS: [&str; 7] = [".exe", ".bat", ".cmd", ".ps1", ".vbs", ".scr", ".msi"];

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Looks through one jar (and the jars bundled inside it). Pure function: no disk access.
pub fn scan_jar(bytes: &[u8], depth: u8) -> Vec<(Level, String)> {
    let mut out: Vec<(Level, String)> = Vec::new();
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else { return out };
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else { continue };
        let name = entry.name().to_lowercase();
        if PROGRAMS.iter().any(|ext| name.ends_with(ext)) {
            out.push((Level::Warn, tr!("Enthält ein Windows-Programm: {}", "Contains a Windows program: {}", entry.name())));
            continue;
        }
        let is_class = name.ends_with(".class");
        let is_jar = name.ends_with(".jar") && depth < 2;
        if !is_class && !is_jar {
            continue;
        }
        if entry.size() > 64 * 1024 * 1024 {
            continue; // nothing legit or malicious hides in a 64 MB class; avoid huge allocations
        }
        let mut data = Vec::with_capacity(entry.size() as usize);
        if entry.read_to_end(&mut data).is_err() {
            continue;
        }
        if is_jar {
            out.extend(scan_jar(&data, depth + 1));
            continue;
        }
        if name.starts_with("dev/neko/") {
            out.push((Level::Danger, tr!("fractureiser: enthält die Klassen der Schadsoftware", "fractureiser: contains the malware's classes")));
        }
        for (marker, de, en) in MARKERS {
            if contains(&data, marker) {
                out.push((Level::Danger, crate::i18n::pick(de, en).to_string()));
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out.dedup_by(|a, b| a.1 == b.1);
    out
}

/// Files fractureiser drops on an infected PC (Windows + Linux paths from the official write-up).
fn system_traces() -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |p: PathBuf| {
        if p.exists() {
            out.push(tr!("Spur von fractureiser auf dem PC gefunden: {}", "Trace of fractureiser found on the PC: {}", p.display()));
        }
    };
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        check(Path::new(&local).join("Microsoft Edge").join("libWebGL64.jar"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        check(Path::new(&home).join(".config").join(".data").join("lib.jar"));
    }
    out
}

type Cache = HashMap<String, Vec<(Level, String)>>;

fn cache_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(paths::data_dir(app)?.join("security-cache.json"))
}

/// Scans all jars of an instance (switched-off ones too: they are one click away from running).
pub async fn scan_instance(app: &AppHandle, instance_id: &str) -> Result<SecurityReport, String> {
    let dir = crate::mods::mods_dir(app, instance_id)?;
    let cache_file = cache_path(app)?;
    let index = crate::mods::read_index(&dir);

    let (mut report, unknown) = tokio::task::spawn_blocking(move || {
        let mut cache: Cache = std::fs::read_to_string(&cache_file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut findings = Vec::new();
        let mut scanned = 0;
        let mut unknown: Vec<(String, String)> = Vec::new(); // (sha1, file name) not linked to Modrinth
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let base = file.strip_suffix(".disabled").unwrap_or(&file).to_string();
            if !base.ends_with(".jar") {
                continue;
            }
            let Ok(bytes) = std::fs::read(entry.path()) else { continue };
            scanned += 1;
            let sha1 = download::sha1_hex(&bytes);
            let hits = cache.entry(sha1.clone()).or_insert_with(|| scan_jar(&bytes, 0));
            for (level, text) in hits.iter() {
                findings.push(Finding { file_name: base.clone(), level: level.clone(), text: text.clone() });
            }
            if !index.iter().any(|e| e.file_name == base && e.project_id.is_some()) {
                unknown.push((sha1, base));
            }
        }
        let _ = std::fs::write(&cache_file, serde_json::to_string(&cache).unwrap_or_default());
        (SecurityReport { scanned, findings, system: system_traces() }, unknown)
    })
    .await
    .map_err(|e| e.to_string())?;

    // Files nobody linked to Modrinth yet: ask Modrinth by checksum. Still unknown = info.
    if !unknown.is_empty() {
        let hashes: Vec<String> = unknown.iter().map(|(h, _)| h.clone()).collect();
        if let Ok(known) = modrinth::versions_by_hash(&hashes).await {
            for (h, name) in unknown {
                if !known.contains_key(&h) {
                    report.findings.push(Finding {
                        file_name: name,
                        level: Level::Info,
                        text: tr!("Nicht von Modrinth: niemand dort hat diese Datei geprüft. Nur behalten, wenn du weißt, woher sie kommt.", "Not from Modrinth: nobody there has checked this file. Only keep it if you know where it comes from."),
                    });
                }
            }
        }
    }
    let rank = |l: &Level| match l {
        Level::Danger => 0,
        Level::Warn => 1,
        Level::Info => 2,
    };
    report.findings.sort_by(|a, b| rank(&a.level).cmp(&rank(&b.level)).then(a.file_name.cmp(&b.file_name)));
    Ok(report)
}

#[tauri::command]
pub async fn security_scan(app: AppHandle, instance_id: String) -> Result<SecurityReport, String> {
    scan_instance(&app, &instance_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (name, data) in files {
                z.start_file(*name, SimpleFileOptions::default()).unwrap();
                z.write_all(data).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn clean_jar_has_no_findings() {
        let j = jar(&[("net/example/Mod.class", b"\xca\xfe\xba\xbe normal code"), ("fabric.mod.json", b"{}")]);
        assert!(scan_jar(&j, 0).is_empty());
    }

    #[test]
    fn finds_fractureiser_and_programs_also_nested() {
        let inner = jar(&[("dev/neko/nekoclient/Client.class", b"\xca\xfe\xba\xbe")]);
        let outer = jar(&[("META-INF/jars/lib.jar", &inner), ("tools/run.exe", b"MZ")]);
        let hits = scan_jar(&outer, 0);
        assert!(hits.iter().any(|(l, _)| *l == Level::Danger));
        assert!(hits.iter().any(|(l, t)| *l == Level::Warn && t.contains("run.exe")));
    }
}
