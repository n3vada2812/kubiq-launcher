//! Discord status ("Rich Presence"): while a game runs, friends on Discord see
//! "Kubiq Client · Minecraft 1.21.11" with the time since it started.
//!
//! Talks to the Discord app on this PC directly over its local IPC pipe, no extra library:
//! each message is [opcode u32 LE][length u32 LE][JSON]. Opcode 0 = handshake with our app id,
//! 1 = command (SET_ACTIVITY). Nothing goes over the internet from here; if Discord isn't
//! running the pipe doesn't exist and we simply do nothing.
//!
//! Needs Kubiq's Discord application id (a public number, not a secret) in `APP_ID`. While it
//! is empty the whole feature stays off.

use serde_json::json;
use std::io::{Read, Write};
use std::sync::Mutex;
use tauri::AppHandle;

/// Discord application id from discord.com/developers (Kubiq app). Empty = feature off.
pub const APP_ID: &str = "1581431514506207346";

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

/// Open connection + which instance it shows.
static CONN: Mutex<Option<(Pipe, String)>> = Mutex::new(None);

#[cfg(windows)]
fn connect() -> Option<Pipe> {
    // Discord opens discord-ipc-0, or -1 … -9 when several Discord apps run.
    (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok())
}

#[cfg(unix)]
fn connect() -> Option<Pipe> {
    let dir = std::env::var("XDG_RUNTIME_DIR").or_else(|_| std::env::var("TMPDIR")).unwrap_or_else(|_| "/tmp".into());
    (0..10).find_map(|i| std::os::unix::net::UnixStream::connect(format!("{dir}/discord-ipc-{i}")).ok())
}

fn send(pipe: &mut Pipe, op: u32, body: &serde_json::Value) -> std::io::Result<()> {
    let data = body.to_string();
    let mut frame = Vec::with_capacity(8 + data.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(data.len() as u32).to_le_bytes());
    frame.extend_from_slice(data.as_bytes());
    pipe.write_all(&frame)?;
    // Read (and drop) Discord's answer, so its buffer never fills up.
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let mut rest = vec![0u8; len.min(64 * 1024)];
    pipe.read_exact(&mut rest)?;
    Ok(())
}

fn nonce() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

fn enabled(app: &AppHandle) -> bool {
    !APP_ID.is_empty() && crate::settings::load(app).discord_status
}

/// Game window showed: set the status. Runs in the background, never holds up the launch.
pub fn playing(app: &AppHandle, id: &str) {
    if !enabled(app) {
        return;
    }
    let Ok(instance) = crate::instances::load(app, id) else { return };
    let id = id.to_string();
    std::thread::spawn(move || {
        let mut guard = CONN.lock().unwrap();
        if guard.is_none() {
            let Some(mut pipe) = connect() else { return };
            if send(&mut pipe, 0, &json!({ "v": 1, "client_id": APP_ID })).is_err() {
                return;
            }
            *guard = Some((pipe, String::new()));
        }
        let title = if instance.managed { "Kubiq Client".to_string() } else { instance.name.clone() };
        let loader = instance.loader.label();
        let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let activity = json!({
            "details": title,
            "state": format!("Minecraft {} · {}", instance.game_version, loader),
            "timestamps": { "start": start },
            // "kubiq" = the logo uploaded under Rich Presence → Art Assets in the Discord app.
            "assets": { "large_image": "kubiq", "large_text": "Kubiq Launcher" },
        });
        let body = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity }, "nonce": nonce() });
        let ok = guard.as_mut().map(|(pipe, _)| send(pipe, 1, &body).is_ok()).unwrap_or(false);
        if ok {
            if let Some((_, shown)) = guard.as_mut() {
                *shown = id;
            }
        } else {
            *guard = None; // Discord closed in between: try again next time
        }
    });
}

/// Game closed: clear the status (only if it still shows this instance).
pub fn stopped(id: &str) {
    let id = id.to_string();
    std::thread::spawn(move || {
        let mut guard = CONN.lock().unwrap();
        let Some((pipe, shown)) = guard.as_mut() else { return };
        if *shown != id {
            return;
        }
        let body = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id() }, "nonce": nonce() });
        if send(pipe, 1, &body).is_err() {
            *guard = None;
        } else {
            shown.clear();
        }
    });
}

/// For the settings page: is the feature built in at all?
#[tauri::command]
pub fn discord_available() -> bool {
    !APP_ID.is_empty()
}
