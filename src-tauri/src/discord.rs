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

/// What the status should say right now. The worker thread turns it into Discord's JSON.
#[derive(Clone)]
enum Want {
    /// Kubiq is open, no game: "In the launcher" since `since` (unix seconds).
    Idle { since: u64 },
    /// A game window is visible.
    Playing { id: String, title: String, state: String, since: u64 },
}

static WANT: Mutex<Option<Want>> = Mutex::new(None);

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn nonce() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

fn activity(want: &Want) -> serde_json::Value {
    // "kubiq" = the logo uploaded under Rich Presence → Art Assets in the Discord app.
    match want {
        Want::Idle { since } => json!({
            "details": crate::i18n::pick("Im Launcher", "In the launcher"),
            "state": crate::i18n::pick("Sucht sich was aus", "Picking what to play"),
            "timestamps": { "start": since },
            "assets": { "large_image": "kubiq", "large_text": "Kubiq Launcher" },
        }),
        Want::Playing { title, state, since, .. } => json!({
            "details": title,
            "state": state,
            "timestamps": { "start": since },
            "assets": { "large_image": "kubiq", "large_text": "Kubiq Launcher" },
        }),
    }
}

/// Starts the status when Kubiq opens. Always on (owner's wish): a background thread keeps
/// the pipe to Discord, reconnects if Discord starts later or restarts, and re-sends whenever
/// the wanted status (or the UI language) changes. Checks every few seconds, costs nothing.
pub fn start() {
    if APP_ID.is_empty() {
        return;
    }
    *WANT.lock().unwrap() = Some(Want::Idle { since: now() });
    std::thread::spawn(|| {
        let mut conn: Option<Pipe> = None;
        let mut sent = String::new(); // last activity JSON Discord got
        loop {
            if conn.is_none() {
                if let Some(mut pipe) = connect() {
                    if send(&mut pipe, 0, &json!({ "v": 1, "client_id": APP_ID })).is_ok() {
                        conn = Some(pipe);
                        sent.clear();
                    }
                }
            }
            if let Some(pipe) = conn.as_mut() {
                let want = WANT.lock().unwrap().clone();
                let act = want.as_ref().map(activity);
                let key = act.as_ref().map(|a| a.to_string()).unwrap_or_default();
                if key != sent {
                    let mut args = json!({ "pid": std::process::id() });
                    if let Some(a) = act {
                        args["activity"] = a;
                    }
                    let body = json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce() });
                    if send(pipe, 1, &body).is_ok() {
                        sent = key;
                    } else {
                        conn = None; // Discord closed: try again on the next round
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

/// Game window showed: switch the status to this instance.
pub fn playing(app: &AppHandle, id: &str) {
    if APP_ID.is_empty() {
        return;
    }
    let Ok(instance) = crate::instances::load(app, id) else { return };
    let title = if instance.managed { "Kubiq Client".to_string() } else { instance.name.clone() };
    let state = format!("Minecraft {} · {}", instance.game_version, instance.loader.label());
    *WANT.lock().unwrap() = Some(Want::Playing { id: id.to_string(), title, state, since: now() });
}

/// Game closed: back to "In the launcher" (only if the status still shows this instance).
pub fn stopped(id: &str) {
    let mut want = WANT.lock().unwrap();
    if matches!(&*want, Some(Want::Playing { id: shown, .. }) if shown == id) {
        *want = Some(Want::Idle { since: now() });
    }
}

/// For the settings page: is the feature built in at all?
#[tauri::command]
pub fn discord_available() -> bool {
    !APP_ID.is_empty()
}

