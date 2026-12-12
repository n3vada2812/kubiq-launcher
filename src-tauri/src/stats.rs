//! Play statistics per instance: every game session (start, length, servers joined) goes into
//! `sessions.json` next to instance.json. The UI turns that into totals and charts (local time
//! zone, so weekdays and hours are the player's own). Nothing leaves the PC.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// Seconds since 1970 when the game window showed.
    pub start: u64,
    pub secs: u64,
    /// Servers joined during the session ("mc.example.net"), in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub servers: Vec<String>,
}

/// Oldest sessions are dropped beyond this (years of playing, a few hundred KB at most).
const MAX_SESSIONS: usize = 5000;

/// Servers seen in the game log of the session that is running now, per instance.
static JOINS: Mutex<Option<HashMap<String, Vec<String>>>> = Mutex::new(None);

/// Server address from a game log line. Minecraft writes "Connecting to <host>, <port>" when
/// joining a server (also for LAN). Only plain host names are kept.
pub fn server_in_line(line: &str) -> Option<String> {
    let rest = &line[line.find("Connecting to ")? + "Connecting to ".len()..];
    let host = rest.split([',', ' ']).next()?.trim().to_lowercase();
    let ok = !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:_[]".contains(c));
    ok.then_some(host)
}

/// Called for every game log line (launch.rs).
pub fn note_log_line(id: &str, line: &str) {
    if let Some(host) = server_in_line(line) {
        let mut guard = JOINS.lock().unwrap();
        guard.get_or_insert_with(HashMap::new).entry(id.to_string()).or_default().push(host);
    }
}

fn file(app: &AppHandle, id: &str) -> Result<std::path::PathBuf, String> {
    Ok(crate::instances::game_dir(app, id)?.with_file_name("sessions.json"))
}

pub fn read(app: &AppHandle, id: &str) -> Vec<Session> {
    file(app, id)
        .ok()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Game closed: saves the session (called from instances::add_playtime with the same numbers).
pub fn record(app: &AppHandle, id: &str, start: u64, secs: u64) {
    let servers = JOINS.lock().unwrap().as_mut().and_then(|m| m.remove(id)).unwrap_or_default();
    if secs < 5 {
        return; // a start that closed right away is no play session
    }
    let mut list = read(app, id);
    list.push(Session { start, secs, servers });
    if list.len() > MAX_SESSIONS {
        list.drain(..list.len() - MAX_SESSIONS);
    }
    if let (Ok(f), Ok(json)) = (file(app, id), serde_json::to_string(&list)) {
        let _ = std::fs::write(f, json);
    }
}

#[tauri::command]
pub fn instance_sessions(app: AppHandle, id: String) -> Result<Vec<Session>, String> {
    crate::instances::game_dir(&app, &id)?; // checks the id
    Ok(read(&app, &id))
}

/// Sessions of every instance (for the overall stats), keyed by instance id.
#[tauri::command]
pub fn all_sessions(app: AppHandle) -> Result<HashMap<String, Vec<Session>>, String> {
    let dir = crate::paths::instances_dir(&app)?;
    let mut out = HashMap::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        let list = read(&app, &id);
        if !list.is_empty() {
            out.insert(id, list);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_servers_in_log_lines() {
        assert_eq!(server_in_line("[12:00:01] [Render thread/INFO]: Connecting to mc.Hypixel.net, 25565").as_deref(), Some("mc.hypixel.net"));
        assert_eq!(server_in_line("Connecting to 192.168.0.5, 25565").as_deref(), Some("192.168.0.5"));
        assert_eq!(server_in_line("Connecting to <script>, 1"), None);
        assert_eq!(server_in_line("Loading world"), None);
    }
}
