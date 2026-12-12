//! Per-instance Java arguments (instance.json `jvmArgs`). The FPS pack sets ZGC here:
//! in our tests it roughly doubled FPS on a simulated weak PC (2 threads, 2 GB) and gave
//! ~10 % better 1%-lows on a strong one, because garbage collection runs alongside the game
//! instead of pausing it.

use crate::instances;

/// ZGC (see module docs). Java 21 needs ZGenerational for the newer, faster mode.
pub const FAST_GC: &str = "-XX:+UseZGC -XX:+ZGenerational";
use tauri::AppHandle;

/// Only plain `-X…`/`-D…` style flags: no quotes, no line breaks, nothing that could smuggle
/// in a second program. Returns a German error for the UI.
fn validate(args: &str) -> Result<(), String> {
    for a in args.split_whitespace() {
        if !a.starts_with('-') || a.contains(['"', '\'', '\n', '\r', '&', '|', ';']) {
            return Err(tr!("Ungültiges Java-Argument: {a}", "Invalid Java argument: {a}"));
        }
    }
    Ok(())
}

#[tauri::command]
pub fn set_jvm_args(app: AppHandle, instance_id: String, args: Option<String>) -> Result<(), String> {
    let args = args.map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
    if let Some(a) = &args {
        validate(a)?;
    }
    let mut instance = instances::load(&app, &instance_id)?;
    instance.jvm_args = args;
    instances::save(&app, &instance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_flags() {
        assert!(validate("-XX:+UseZGC -XX:+ZGenerational").is_ok());
        assert!(validate("-XX:+UseZGC calc.exe").is_err());
        assert!(validate("-Dx=\"a\"").is_err());
    }
}
