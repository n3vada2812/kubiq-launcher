//! Welten-Browser: lists the worlds of an instance (minecraft\saves\<folder>) with name,
//! picture, game mode, version, size and last played, and makes zip backups of them.
//!
//! ```text
//! <data>\world-backups\<instance id>\<world folder>__<ms since 1970>.zip
//! ```
//! A backup zip holds the world folder's content (paths relative to the world folder), so
//! restoring it is just "unpack into saves\<name>".
//!
//! Name, game mode etc. come from `level.dat`: a gzip-compressed NBT file (Minecraft's own
//! binary format). We only read the few values we show, with the small reader below.

use crate::{instances, paths};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use zip::write::SimpleFileOptions;

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct World {
    /// Folder name inside `saves` (unique, used as the id).
    pub folder: String,
    /// Name shown in Minecraft (can differ from the folder name).
    pub name: String,
    /// Full path, for "Ordner zeigen".
    pub path: String,
    /// Milliseconds since 1970, from level.dat (0 = unknown).
    pub last_played: i64,
    /// "survival" | "creative" | "adventure" | "spectator" | "" (unknown)
    pub game_mode: String,
    pub hardcore: bool,
    pub cheats: bool,
    /// Minecraft version the world was last saved with, e.g. "1.21.11" ("" for very old worlds).
    pub version: String,
    pub size: u64,
    /// icon.png as data URL (the picture Minecraft takes when you first leave the world).
    pub icon: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackup {
    /// File name of the zip (used as the id).
    pub file: String,
    /// World folder the backup was made from.
    pub folder: String,
    /// Milliseconds since 1970.
    pub created: u64,
    pub size: u64,
    /// Made by "Welten vor dem Spielen sichern" (only the newest few of those are kept).
    pub auto: bool,
}

// ---------- NBT (just enough to read level.dat) ----------

#[derive(Debug, Clone, PartialEq)]
enum Nbt {
    Num(f64),
    Str(String),
    Compound(Vec<(String, Nbt)>),
    /// Lists (servers.dat keeps its servers in one).
    List(Vec<Nbt>),
    /// Byte/int/long arrays: we never need their content.
    Other,
}

impl Nbt {
    fn get(&self, key: &str) -> Option<&Nbt> {
        match self {
            Nbt::Compound(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn num(&self) -> Option<f64> {
        if let Nbt::Num(n) = self { Some(*n) } else { None }
    }
    fn str(&self) -> Option<&str> {
        if let Nbt::Str(s) = self { Some(s) } else { None }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    /// Nesting depth: a broken/malicious file can't make us recurse forever.
    depth: u32,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn i16(&mut self) -> Option<i16> {
        Some(i16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_be_bytes(self.take(8)?.try_into().ok()?))
    }
    fn string(&mut self) -> Option<String> {
        let len = u16::from_be_bytes(self.take(2)?.try_into().ok()?) as usize;
        // Java's "modified UTF-8" is plain UTF-8 for everything a world name normally contains.
        Some(String::from_utf8_lossy(self.take(len)?).into_owned())
    }
    /// Length of a list/array; negative counts as empty.
    fn len(&mut self) -> Option<usize> {
        Some(self.i32()?.max(0) as usize)
    }

    fn payload(&mut self, tag: u8) -> Option<Nbt> {
        Some(match tag {
            1 => Nbt::Num(self.u8()? as i8 as f64),
            2 => Nbt::Num(self.i16()? as f64),
            3 => Nbt::Num(self.i32()? as f64),
            4 => Nbt::Num(self.i64()? as f64),
            5 => Nbt::Num(f32::from_be_bytes(self.take(4)?.try_into().ok()?) as f64),
            6 => Nbt::Num(f64::from_be_bytes(self.take(8)?.try_into().ok()?)),
            7 => {
                let n = self.len()?;
                self.take(n)?;
                Nbt::Other
            }
            8 => Nbt::Str(self.string()?),
            9 => {
                let inner = self.u8()?;
                let n = self.len()?;
                Nbt::List(self.nested(|r| {
                    // No with_capacity(n): n comes from the file and could be huge.
                    let mut items = Vec::new();
                    for _ in 0..n {
                        items.push(r.payload(inner)?);
                    }
                    Some(items)
                })?)
            }
            10 => self.nested(|r| {
                let mut items = Vec::new();
                loop {
                    let t = r.u8()?;
                    if t == 0 {
                        break;
                    }
                    let name = r.string()?;
                    items.push((name, r.payload(t)?));
                }
                Some(Nbt::Compound(items))
            })?,
            11 => {
                let n = self.len()?;
                self.take(n.checked_mul(4)?)?;
                Nbt::Other
            }
            12 => {
                let n = self.len()?;
                self.take(n.checked_mul(8)?)?;
                Nbt::Other
            }
            _ => return None,
        })
    }

    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth > 64 {
            return None;
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }
}

/// Parses uncompressed NBT bytes: one named root tag (normally a compound).
fn parse_nbt(data: &[u8]) -> Option<Nbt> {
    let mut r = Reader { data, pos: 0, depth: 0 };
    let tag = r.u8()?;
    r.string()?; // root name, usually ""
    r.payload(tag)
}

/// level.dat is gzip-compressed (very old worlds may not be).
fn read_level_dat(path: &Path) -> Option<Nbt> {
    let raw = fs::read(path).ok()?;
    let mut data = Vec::new();
    if raw.starts_with(&[0x1f, 0x8b]) {
        // Cap at 32 MB unpacked: level.dat is a few KB, anything bigger is broken.
        flate2::read::GzDecoder::new(&raw[..]).take(32 << 20).read_to_end(&mut data).ok()?;
    } else {
        data = raw;
    }
    parse_nbt(&data)
}

// ---------- worlds ----------

fn saves_dir(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    Ok(instances::game_dir(app, instance_id)?.join("saves"))
}

/// A world folder name from the UI: a plain name, never a path.
fn check_folder(folder: &str) -> Result<(), String> {
    let bad = folder.is_empty() || folder == "." || folder == ".." || folder.contains(['/', '\\', ':']);
    if bad { Err(tr!("Ungültiger Weltname.", "Invalid world name.")) } else { Ok(()) }
}

fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(path) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

fn game_mode_name(n: f64) -> &'static str {
    match n as i64 {
        0 => "survival",
        1 => "creative",
        2 => "adventure",
        3 => "spectator",
        _ => "",
    }
}

/// Reads one world folder. None if it isn't a world (no level.dat).
fn read_world(path: &Path) -> Option<World> {
    let level = path.join("level.dat");
    if !level.is_file() {
        return None;
    }
    let folder = path.file_name()?.to_string_lossy().into_owned();
    let mut w = World { folder: folder.clone(), name: folder, path: path.to_string_lossy().into_owned(), ..Default::default() };
    if let Some(data) = read_level_dat(&level).as_ref().and_then(|n| n.get("Data")) {
        if let Some(name) = data.get("LevelName").and_then(Nbt::str).filter(|s| !s.trim().is_empty()) {
            w.name = name.to_string();
        }
        w.last_played = data.get("LastPlayed").and_then(Nbt::num).unwrap_or(0.0) as i64;
        w.game_mode = data.get("GameType").and_then(Nbt::num).map(game_mode_name).unwrap_or("").to_string();
        w.hardcore = data.get("hardcore").and_then(Nbt::num).is_some_and(|n| n != 0.0);
        w.cheats = data.get("allowCommands").and_then(Nbt::num).is_some_and(|n| n != 0.0);
        w.version = data.get("Version").and_then(|v| v.get("Name")).and_then(Nbt::str).unwrap_or("").to_string();
    }
    w.size = dir_size(path);
    w.icon = fs::read(path.join("icon.png")).ok().filter(|b| b.starts_with(b"\x89PNG")).map(|b| format!("data:image/png;base64,{}", crate::inspect::base64(&b)));
    Some(w)
}

fn list(app: &AppHandle, instance_id: &str) -> Result<Vec<World>, String> {
    let saves = saves_dir(app, instance_id)?;
    let mut worlds: Vec<World> = fs::read_dir(&saves)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| read_world(&e.path())).collect())
        .unwrap_or_default();
    worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    Ok(worlds)
}

// ---------- backups ----------

fn backups_dir(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    instances::game_dir(app, instance_id)?; // validates the id
    Ok(paths::data_dir(app)?.join("world-backups").join(instance_id))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// "<folder>__<ms>.zip" (or ".auto.zip" for automatic ones) → (folder, ms)
fn parse_backup_name(file: &str) -> Option<(String, u64)> {
    let stem = file.strip_suffix(".auto.zip").or_else(|| file.strip_suffix(".zip"))?;
    let (folder, ms) = stem.rsplit_once("__")?;
    Some((folder.to_string(), ms.parse().ok()?))
}

/// Zips one world. Blocking.
fn backup(app: &AppHandle, instance_id: &str, folder: &str) -> Result<WorldBackup, String> {
    make_backup(app, instance_id, folder, false)
}

fn make_backup(app: &AppHandle, instance_id: &str, folder: &str, auto: bool) -> Result<WorldBackup, String> {
    check_folder(folder)?;
    let world = saves_dir(app, instance_id)?.join(folder);
    if !world.join("level.dat").is_file() {
        return Err(tr!("Diese Welt gibt es nicht mehr.", "This world no longer exists."));
    }
    let dir = backups_dir(app, instance_id)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let created = now_ms();
    let file = if auto { format!("{folder}__{created}.auto.zip") } else { format!("{folder}__{created}.zip") };
    let part = dir.join(format!("{file}.part"));

    fn walk(base: &Path, path: &Path, out: &mut Vec<(PathBuf, String)>) {
        let Ok(rd) = fs::read_dir(path) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                // Locked by Minecraft while the world is open; not needed for a restore.
                if rel.file_name().is_some_and(|n| n == "session.lock") {
                    continue;
                }
                out.push((p.clone(), rel.to_string_lossy().replace('\\', "/")));
            }
        }
    }
    let mut files = Vec::new();
    walk(&world, &world, &mut files);
    {
        let mut zip = zip::ZipWriter::new(File::create(&part).map_err(|e| e.to_string())?);
        for (path, rel) in &files {
            // Region files (.mca) are already compressed: storing is much faster, barely bigger.
            let method = if rel.ends_with(".mca") { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            let opts = SimpleFileOptions::default().compression_method(method).large_file(true);
            let Ok(mut src) = File::open(path) else { continue };
            zip.start_file(rel.as_str(), opts).map_err(|e| e.to_string())?;
            io::copy(&mut src, &mut zip).map_err(|e| format!("{rel}: {e}"))?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    let target = dir.join(&file);
    fs::rename(&part, &target).map_err(|e| e.to_string())?;
    Ok(WorldBackup { file, folder: folder.to_string(), created, size: fs::metadata(&target).map(|m| m.len()).unwrap_or(0), auto })
}

fn list_backups(app: &AppHandle, instance_id: &str) -> Result<Vec<WorldBackup>, String> {
    let dir = backups_dir(app, instance_id)?;
    let mut out: Vec<WorldBackup> = fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let file = e.file_name().to_string_lossy().into_owned();
                    let (folder, created) = parse_backup_name(&file)?;
                    Some(WorldBackup { size: e.metadata().map(|m| m.len()).unwrap_or(0), auto: file.ends_with(".auto.zip"), file, folder, created })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(out)
}

/// Automatic backups kept per world; older automatic ones are deleted, manual ones never.
const AUTO_KEEP: usize = 3;

/// "Welten vor dem Spielen sichern": before a start, zips every world that has no backup
/// (manual or automatic) from the last 20 hours, so at most about once a day. Blocking.
/// Returns how many worlds were saved. Errors on single worlds are skipped: a backup must
/// never stop the game from starting.
pub fn auto_backup_all(app: &AppHandle, instance_id: &str) -> usize {
    let Ok(saves) = saves_dir(app, instance_id) else { return 0 };
    let existing = list_backups(app, instance_id).unwrap_or_default();
    let day_ago = now_ms().saturating_sub(20 * 60 * 60 * 1000);
    let mut made = 0;
    for e in fs::read_dir(&saves).into_iter().flatten().flatten() {
        let folder = e.file_name().to_string_lossy().into_owned();
        if !e.path().join("level.dat").is_file() || check_folder(&folder).is_err() {
            continue;
        }
        if existing.iter().any(|b| b.folder == folder && b.created >= day_ago) {
            continue;
        }
        if make_backup(app, instance_id, &folder, true).is_ok() {
            made += 1;
        }
        // list is newest first: everything after the first AUTO_KEEP automatic ones goes.
        let autos: Vec<WorldBackup> = list_backups(app, instance_id).unwrap_or_default().into_iter().filter(|b| b.auto && b.folder == folder).collect();
        if let Ok(dir) = backups_dir(app, instance_id) {
            for old in autos.iter().skip(AUTO_KEEP) {
                let _ = fs::remove_file(dir.join(&old.file));
            }
        }
    }
    made
}

/// A backup file name from the UI must be one of ours, not a path.
fn backup_path(app: &AppHandle, instance_id: &str, file: &str) -> Result<PathBuf, String> {
    let (folder, _) = parse_backup_name(file).ok_or_else(|| tr!("Ungültiges Backup.", "Invalid backup."))?;
    check_folder(&folder)?;
    if file.contains(['/', '\\', ':']) {
        return Err(tr!("Ungültiges Backup.", "Invalid backup."));
    }
    let path = backups_dir(app, instance_id)?.join(file);
    if !path.is_file() {
        return Err(tr!("Dieses Backup gibt es nicht mehr.", "This backup no longer exists."));
    }
    Ok(path)
}

/// Unpacks a backup as a world. Never overwrites: if the folder exists, "<name> (2)" etc.
/// Returns the new folder name. Blocking.
fn restore(app: &AppHandle, instance_id: &str, file: &str) -> Result<String, String> {
    let path = backup_path(app, instance_id, file)?;
    let (folder, _) = parse_backup_name(file).ok_or_else(|| tr!("Ungültiges Backup.", "Invalid backup."))?;
    let saves = saves_dir(app, instance_id)?;
    let mut name = folder.clone();
    let mut n = 2;
    while saves.join(&name).exists() {
        name = format!("{folder} ({n})");
        n += 1;
    }
    let target = saves.join(&name);
    let mut zip = zip::ZipArchive::new(File::open(&path).map_err(|e| e.to_string())?).map_err(|e| tr!("Backup ist beschädigt: {e}", "Backup is damaged: {e}"))?;
    let result = (|| {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            // enclosed_name() refuses "../" paths: a broken zip can't write outside the world.
            let Some(rel) = entry.enclosed_name() else { continue };
            if entry.is_dir() {
                continue;
            }
            let out = target.join(rel);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut f = File::create(&out).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
            f.flush().map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&target); // no half-restored world left behind
        return Err(e);
    }
    Ok(name)
}

fn ensure_not_running(app: &AppHandle, id: &str) -> Result<(), String> {
    use tauri::Manager;
    if app.state::<crate::launch::Running>().is_running(id) {
        return Err(tr!("Die Instanz läuft gerade. Bitte erst das Spiel schließen.", "The instance is running. Please close the game first."));
    }
    Ok(())
}

// ---------- servers + "Direkt beitreten" ----------

/// One entry of Minecraft's multiplayer list (servers.dat).
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    pub ip: String,
    /// Server icon as data URL, if Minecraft has saved one.
    pub icon: Option<String>,
}

/// servers.dat is plain (uncompressed) NBT: { servers: [ {name, ip, icon?}, ... ] }.
fn read_servers(game_dir: &Path) -> Vec<Server> {
    let Ok(raw) = fs::read(game_dir.join("servers.dat")) else { return Vec::new() };
    let Some(root) = parse_nbt(&raw) else { return Vec::new() };
    let Some(Nbt::List(list)) = root.get("servers") else { return Vec::new() };
    list.iter()
        .filter_map(|s| {
            let ip = s.get("ip")?.str()?.trim().to_string();
            if !valid_address(&ip) {
                return None;
            }
            let name = s.get("name").and_then(Nbt::str).unwrap_or(&ip).to_string();
            // The icon is base64 PNG already; only accept base64 characters.
            let icon = s
                .get("icon")
                .and_then(Nbt::str)
                .filter(|b| !b.is_empty() && b.len() < 200_000 && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
                .map(|b| format!("data:image/png;base64,{b}"));
            Some(Server { name, ip, icon })
        })
        .collect()
}

/// A server address as Minecraft accepts it: host or IP, optional port. Nothing else, so the
/// join file can never carry anything unexpected.
pub fn valid_address(ip: &str) -> bool {
    !ip.is_empty() && ip.len() <= 253 && ip.bytes().all(|c| c.is_ascii_alphanumeric() || b".-_:[]".contains(&c))
}

/// File the Kubiq Client mod reads on the main menu: it then opens that world / server.
/// Written right before Play; deleted by the mod as soon as it is read.
fn join_file(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    Ok(instances::game_dir(app, instance_id)?.join("kubiq-join"))
}

#[tauri::command]
pub async fn list_servers(app: AppHandle, instance_id: String) -> Result<Vec<Server>, String> {
    blocking(move || {
        Ok(read_servers(&instances::game_dir(&app, &instance_id)?))
    })
    .await
}

/// kind "world" (target = save folder), "server" (target = address) or "none" (clear).
#[tauri::command]
pub fn set_join_target(app: AppHandle, instance_id: String, kind: String, target: String) -> Result<(), String> {
    let file = join_file(&app, &instance_id)?;
    let content = match kind.as_str() {
        "none" => {
            let _ = fs::remove_file(&file);
            return Ok(());
        }
        "world" => {
            check_folder(&target)?;
            if target.contains(['\n', '\r']) {
                return Err(tr!("Ungültiger Weltname.", "Invalid world name."));
            }
            format!("world\n{target}\n")
        }
        "server" => {
            if !valid_address(&target) {
                return Err(tr!("Ungültige Serveradresse", "Invalid server address"));
            }
            format!("server\n{target}\n")
        }
        _ => return Err("unknown join kind".into()),
    };
    fs::write(&file, content).map_err(|e| e.to_string())
}

/// Runs blocking file work on a worker thread, so the window stays responsive.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_worlds(app: AppHandle, instance_id: String) -> Result<Vec<World>, String> {
    blocking(move || list(&app, &instance_id)).await
}

#[tauri::command]
pub async fn backup_world(app: AppHandle, instance_id: String, folder: String) -> Result<WorldBackup, String> {
    blocking(move || backup(&app, &instance_id, &folder)).await
}

#[tauri::command]
pub fn list_world_backups(app: AppHandle, instance_id: String) -> Result<Vec<WorldBackup>, String> {
    list_backups(&app, &instance_id)
}

#[tauri::command]
pub async fn restore_world_backup(app: AppHandle, instance_id: String, file: String) -> Result<String, String> {
    ensure_not_running(&app, &instance_id)?;
    blocking(move || restore(&app, &instance_id, &file)).await
}

#[tauri::command]
pub fn delete_world_backup(app: AppHandle, instance_id: String, file: String) -> Result<(), String> {
    let path = backup_path(&app, &instance_id, &file)?;
    fs::remove_file(path).map_err(|e| e.to_string())
}

/// Deletes a world, but always makes a backup first: a deleted world can be restored.
#[tauri::command]
pub async fn delete_world(app: AppHandle, instance_id: String, folder: String) -> Result<WorldBackup, String> {
    ensure_not_running(&app, &instance_id)?;
    blocking(move || {
        let saved = backup(&app, &instance_id, &folder)?;
        fs::remove_dir_all(saves_dir(&app, &instance_id)?.join(&folder)).map_err(|e| tr!("Konnte die Welt nicht löschen: {e}", "Could not delete the world: {e}"))?;
        Ok(saved)
    })
    .await
}

/// Called when an instance is deleted: its world backups go too.
pub fn delete_all(app: &AppHandle, instance_id: &str) {
    if let Ok(d) = backups_dir(app, instance_id) {
        let _ = fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn server_addresses() {
        assert!(super::valid_address("mc.hypixel.net"));
        assert!(super::valid_address("127.0.0.1:25566"));
        assert!(!super::valid_address("evil\nworld"));
        assert!(!super::valid_address(""));
    }

    use super::*;

    /// Builds a tiny level.dat-like NBT: { "": { Data: { LevelName, GameType, LastPlayed, Version: { Name } } } }
    fn sample() -> Vec<u8> {
        fn name(out: &mut Vec<u8>, s: &str) {
            out.extend((s.len() as u16).to_be_bytes());
            out.extend(s.as_bytes());
        }
        let mut b = vec![10];
        name(&mut b, "");
        b.push(10);
        name(&mut b, "Data");
        b.push(8);
        name(&mut b, "LevelName");
        name(&mut b, "Meine Welt");
        b.push(3);
        name(&mut b, "GameType");
        b.extend(1i32.to_be_bytes());
        b.push(4);
        name(&mut b, "LastPlayed");
        b.extend(1_700_000_000_000i64.to_be_bytes());
        // A list and an int array we must skip correctly.
        b.push(9);
        name(&mut b, "Skip");
        b.push(3);
        b.extend(2i32.to_be_bytes());
        b.extend(7i32.to_be_bytes());
        b.extend(8i32.to_be_bytes());
        b.push(11);
        name(&mut b, "Arr");
        b.extend(1i32.to_be_bytes());
        b.extend(5i32.to_be_bytes());
        b.push(10);
        name(&mut b, "Version");
        b.push(8);
        name(&mut b, "Name");
        name(&mut b, "1.21.11");
        b.push(0); // end Version
        b.push(0); // end Data
        b.push(0); // end root
        b
    }

    #[test]
    fn reads_level_dat_values() {
        let root = parse_nbt(&sample()).unwrap();
        let data = root.get("Data").unwrap();
        assert_eq!(data.get("LevelName").and_then(Nbt::str), Some("Meine Welt"));
        assert_eq!(data.get("GameType").and_then(Nbt::num).map(game_mode_name), Some("creative"));
        assert_eq!(data.get("LastPlayed").and_then(Nbt::num), Some(1_700_000_000_000.0));
        assert_eq!(data.get("Version").and_then(|v| v.get("Name")).and_then(Nbt::str), Some("1.21.11"));
    }

    #[test]
    fn broken_nbt_does_not_panic() {
        let s = sample();
        for cut in 0..s.len() {
            let _ = parse_nbt(&s[..cut]);
        }
        // Absurd list length: must fail, not allocate or loop forever.
        let mut b = vec![9, 0, 0, 3];
        b.extend(i32::MAX.to_be_bytes());
        assert!(parse_nbt(&b).is_none());
    }

    #[test]
    fn backup_names_and_folders() {
        assert_eq!(parse_backup_name("Neue Welt__1700.zip"), Some(("Neue Welt".into(), 1700)));
        assert_eq!(parse_backup_name("a__b__5.zip"), Some(("a__b".into(), 5)));
        assert!(parse_backup_name("x.zip").is_none());
        assert_eq!(parse_backup_name("Welt__42.auto.zip"), Some(("Welt".into(), 42)));
        assert!(check_folder("..").is_err());
        assert!(check_folder("a/b").is_err());
        assert!(check_folder("C:x").is_err());
        assert!(check_folder("Neue Welt").is_ok());
    }
}
