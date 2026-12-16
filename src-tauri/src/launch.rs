//! Starting Minecraft.
//!
//! Steps when the player clicks "Spielen":
//! 1. read the version JSON from Mojang
//! 2. make sure the right Java is installed
//! 3. download game jar, libraries, sounds/textures (skips what's already there)
//! 4. unpack native .dll files
//! 5. build the Java command line and start the game
//! 6. forward the game's console output to the UI until it closes
//!
//! The UI is kept informed through events:
//! - `launch-progress` { instanceId, stage, done, total }
//! - `game-log`        { instanceId, line }
//! - `game-state`      { instanceId, state: "preparing" | "running" | "stopped" | "crashed" | "failed", code?, message? }

use crate::instances::{self, Loader};
use crate::mojang::{self, Argument, OneOrMany, VersionJson};
use crate::{download, forge, java, loaders, paths, settings, versions::VersionCache};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::oneshot;

/// Which instances are currently preparing or running (so you can't start one twice).
/// Once the game process exists, the entry holds a "stop" button for it.
#[derive(Default)]
pub struct Running(Mutex<HashMap<String, Option<oneshot::Sender<()>>>>);

impl Running {
    pub fn is_running(&self, id: &str) -> bool {
        self.0.lock().unwrap().contains_key(id)
    }

    /// Reserves the instance. Returns false if it's already preparing/running.
    fn start(&self, id: &str) -> bool {
        let mut map = self.0.lock().unwrap();
        if map.contains_key(id) {
            return false;
        }
        map.insert(id.to_string(), None);
        true
    }

    fn finish(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }
}

/// Games started hidden for "Schnellstart" (instance id → process id, 0 while preparing).
/// Such a game waits invisibly at the title screen until show_client() reveals it.
#[derive(Default)]
pub struct Hidden(Mutex<HashMap<String, u32>>);

/// The file the client mod watches for (see client-mod Prewarm.java).
fn show_signal(game_dir: &Path) -> PathBuf {
    game_dir.join("kubiq-show")
}

/// Stops a game waiting hidden (so mods can change, or Schnellstart was switched off) and
/// waits until it is gone. Returns false if the instance wasn't waiting hidden.
pub fn stop_hidden(app: &AppHandle, id: &str) -> bool {
    let Some(pid) = app.state::<Hidden>().0.lock().unwrap().get(id).copied() else {
        return false;
    };
    // Kill right away by process id (nothing to save: it only sat at the title screen), then
    // also tell the wait task, and wait until the instance counts as stopped.
    if pid != 0 && kill_pid(pid) {
        // Dead for sure: free the instance now instead of waiting for the background task
        // to notice. It still removes the Hidden entry, so the UI gets "stopped", no crash dialog.
        app.state::<Running>().finish(id);
        return true;
    }
    if let Some(stop) = app.state::<Running>().0.lock().unwrap().get_mut(id).and_then(Option::take) {
        let _ = stop.send(());
    }
    for _ in 0..100 {
        if !app.state::<Running>().is_running(id) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    true
}

fn kill_pid(pid: u32) -> bool {
    #[cfg(windows)]
    let cmd = {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/F"]);
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd
    };
    #[cfg(not(windows))]
    let cmd = {
        let mut cmd = std::process::Command::new("kill");
        cmd.args(["-9", &pid.to_string()]);
        cmd
    };
    let mut cmd = cmd;
    cmd.status().is_ok_and(|s| s.success())
}

/// Kubiq is closing: hidden games must not stay behind invisibly.
pub fn kill_all_hidden(app: &AppHandle) {
    for pid in app.state::<Hidden>().0.lock().unwrap().values().copied().filter(|p| *p != 0) {
        kill_pid(pid);
    }
}

/// Tauri command: force-closes a running game (for when it hangs).
#[tauri::command]
pub fn stop_instance(running: State<'_, Running>, id: String) -> Result<(), String> {
    match running.0.lock().unwrap().get_mut(&id).and_then(Option::take) {
        Some(stop) => {
            let _ = stop.send(());
            Ok(())
        }
        None => Err(tr!("Das Spiel läuft gerade nicht.", "The game is not running.")),
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress<'a> {
    instance_id: &'a str,
    stage: &'a str,
    done: u64,
    total: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GameState<'a> {
    instance_id: &'a str,
    state: &'a str,
    code: Option<i32>,
    message: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GameLog<'a> {
    instance_id: &'a str,
    line: &'a str,
}

fn emit_state(app: &AppHandle, id: &str, state: &str, code: Option<i32>, message: Option<String>) {
    // Discord status follows the visible game ("warm" = hidden Schnellstart copy, not playing).
    match state {
        "running" => crate::discord::playing(app, id),
        "stopped" | "crashed" | "failed" => crate::discord::stopped(id),
        _ => {}
    }
    let _ = app.emit("game-state", GameState { instance_id: id, state, code, message });
}

/// When the current launch started; debug builds print how long each stage took, so a
/// slow start can be traced to one step ("[start] +1.84 s  Prüfe Spieldateien …").
static LAUNCH_T0: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);

fn time_stage(stage: &str) {
    if !cfg!(debug_assertions) {
        return;
    }
    let mut t = LAUNCH_T0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t0, last)) = t.as_mut() {
        if last != stage {
            eprintln!("[start] +{:.2} s  {stage}", t0.elapsed().as_secs_f64());
            *last = stage.to_string();
        }
    }
}

fn emit_progress(app: &AppHandle, id: &str, stage: &str, done: u64, total: u64) {
    time_stage(stage);
    let _ = app.emit("launch-progress", Progress { instance_id: id, stage, done, total });
}

/// Mojang's logging config makes the game print XML (meant for the official launcher):
///
/// ```text
/// <log4j:Event logger="..." timestamp="..." level="INFO" thread="Render thread">
///   <log4j:Message><![CDATA[Sound engine started]]></log4j:Message>
/// </log4j:Event>
/// ```
///
/// This turns those blocks back into normal lines: `[Render thread/INFO]: Sound engine started`.
/// Lines that aren't XML pass through unchanged.
#[derive(Default)]
struct LogParser {
    event: Option<String>,
}

impl LogParser {
    fn push(&mut self, line: &str) -> Vec<String> {
        if self.event.is_none() && !line.trim_start().starts_with("<log4j:Event") {
            return vec![line.to_string()];
        }
        let buf = self.event.get_or_insert_with(String::new);
        buf.push_str(line);
        buf.push('\n');
        if !line.contains("</log4j:Event>") {
            return Vec::new();
        }
        let event = self.event.take().unwrap_or_default();
        Self::format(&event)
    }

    fn attr<'a>(text: &'a str, name: &str) -> &'a str {
        let key = format!(" {name}=\"");
        text.find(&key)
            .and_then(|i| text[i + key.len()..].split('"').next())
            .unwrap_or("")
    }

    fn cdata<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
        let start = text.find(&format!("<log4j:{tag}>"))?;
        let rest = &text[start..];
        let open = rest.find("<![CDATA[")? + "<![CDATA[".len();
        let close = rest[open..].find("]]>")? + open;
        Some(rest[open..close].trim_end())
    }

    fn format(event: &str) -> Vec<String> {
        let mut out = vec![format!(
            "[{}/{}]: {}",
            Self::attr(event, "thread"),
            Self::attr(event, "level"),
            Self::cdata(event, "Message").unwrap_or("")
        )];
        if let Some(trace) = Self::cdata(event, "Throwable") {
            out.extend(trace.lines().map(str::to_string));
        }
        out
    }
}

/// The account the game is started with.
struct Account {
    name: String,
    uuid: String,
    access_token: String,
    user_type: &'static str,
}

/// Offline accounts get the same UUID as Minecraft's own offline mode:
/// a version-3 UUID made from "OfflinePlayer:<name>".
fn offline_uuid(name: &str) -> String {
    let mut bytes = md5::compute(format!("OfflinePlayer:{name}")).0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Replaces every ${key} in `text` with its value.
fn substitute(text: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = text.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

/// Turns the version's argument list (strings + rule-guarded values) into plain strings.
fn expand(args: &[Argument], vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        match arg {
            Argument::Plain(s) => out.push(substitute(s, vars)),
            Argument::Ruled { rules, value } => {
                if mojang::rules_allow(Some(rules)) {
                    match value {
                        OneOrMany::One(s) => out.push(substitute(s, vars)),
                        OneOrMany::Many(list) => out.extend(list.iter().map(|s| substitute(s, vars))),
                    }
                }
            }
        }
    }
    out
}

/// Builds the full Java command line (everything after `javaw.exe`).
fn build_args(
    version: &VersionJson,
    vars: &HashMap<&str, String>,
    memory_mb: u32,
    logging_arg: Option<String>,
    extra_jvm: Option<&str>,
) -> Vec<String> {
    let mut args = vec![format!("-Xmx{memory_mb}M"), "-Xms512M".to_string()];
    // The instance's own Java arguments come right after memory, before Minecraft's own ones.
    // Simple space split: no quoting, so values with spaces aren't supported (not needed for -XX flags).
    args.extend(extra_jvm.unwrap_or_default().split_whitespace().map(str::to_string));

    match &version.arguments {
        Some(a) if !a.jvm.is_empty() => args.extend(expand(&a.jvm, vars)),
        // Old versions don't list JVM arguments, so we add the standard ones.
        _ => {
            args.push(substitute("-Djava.library.path=${natives_directory}", vars));
            args.push("-cp".into());
            args.push(vars["classpath"].clone());
        }
    }
    if let Some(arg) = logging_arg {
        args.push(arg);
    }

    args.push(version.main_class.clone());

    if let Some(a) = &version.arguments {
        args.extend(expand(&a.game, vars));
    } else if let Some(legacy) = &version.minecraft_arguments {
        // Split first, then fill in, so paths with spaces stay one argument.
        args.extend(legacy.split_whitespace().map(|s| substitute(s, vars)));
    }
    args
}

/// Installs (if needed) the Java runtime this version asks for.
async fn ensure_java(app: &AppHandle, id: &str, meta: &Path, version: &VersionJson) -> Result<PathBuf, String> {
    let java = version.java_version.as_ref();
    let component = java.map(|j| j.component.as_str()).unwrap_or("jre-legacy");
    let major = java.map(|j| j.major_version).unwrap_or(8);
    java::ensure_runtime(meta, component, |done, total| emit_progress(app, id, &tr!("Lade Java {major} …", "Loading Java {major} …"), done, total))
        .await
}

/// Everything that can fail before the game window opens.
async fn prepare(
    app: &AppHandle,
    cache: &VersionCache,
    instance: &instances::Instance,
) -> Result<(std::path::PathBuf, Vec<String>, std::path::PathBuf), String> {
    let id = instance.id.as_str();
    let settings = settings::load(app);
    // Signed in with Microsoft → real account (fresh token every launch).
    // Not signed in → only development builds may use the offline test account;
    // release builds never get an offline mode, the game has to be bought.
    let account = if crate::auth::load_account(app).is_some() {
        emit_progress(app, id, &tr!("Melde bei Minecraft an …", "Signing in to Minecraft …"), 0, 0);
        let a = crate::auth::game_account(app).await?;
        Account { name: a.info.name, uuid: a.info.uuid, access_token: a.access_token, user_type: "msa" }
    } else if cfg!(debug_assertions) {
        Account {
            uuid: offline_uuid(&settings.player_name),
            name: settings.player_name.clone(),
            access_token: "0".into(),
            user_type: "legacy",
        }
    } else {
        return Err(tr!("Bitte zuerst in den Einstellungen mit Microsoft anmelden.", "Please sign in with Microsoft in the settings first."));
    };

    let meta = paths::meta_dir(app)?;
    let game_dir = paths::instances_dir(app)?.join(id).join("minecraft");
    std::fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;

    // 1. Version JSON
    emit_progress(app, id, &tr!("Lade Versionsinfos …", "Loading version info …"), 0, 0);
    let entry = cache.find(&instance.game_version).await?;
    let vanilla = mojang::load_version_json(&meta, &entry.id, &entry.url, &entry.sha1).await?;

    // 2. Java
    let java_bin = ensure_java(app, id, &meta, &vanilla).await?;

    // 3. Mod loader: put its version JSON on top of vanilla.
    let version = match instance.loader {
        Loader::Vanilla => vanilla,
        loader => {
            let loader_version = match &instance.loader_version {
                Some(v) => v.clone(),
                None => {
                    // Created without a pick → use the recommended one and remember it.
                    emit_progress(app, id, &tr!("Suche {}-Version …", "Finding {} version …", loader.label()), 0, 0);
                    let v = loaders::default_version(loader, &instance.game_version).await?;
                    let mut updated = instance.clone();
                    updated.loader_version = Some(v.clone());
                    instances::save(app, &updated)?;
                    v
                }
            };
            let profile = match loader {
                Loader::Fabric | Loader::Quilt => {
                    emit_progress(app, id, &tr!("Lade {} …", "Loading {} …", loader.label()), 0, 0);
                    loaders::fabric_like_profile(&meta, loader, &instance.game_version, &loader_version).await?
                }
                _ => {
                    // Forge's installer patches the vanilla game jar, so that must be downloaded first.
                    let client_jar = mojang::client_jar_path(&meta, &vanilla.id);
                    let c = &vanilla.downloads.client;
                    download::fetch_all(
                        vec![download::Job { url: c.url.clone(), path: client_jar.clone(), sha1: c.sha1.clone(), size: c.size }],
                        |d, t| emit_progress(app, id, &tr!("Lade Spiel …", "Loading game …"), d, t),
                    )
                    .await?;
                    let report = |stage: &str, d: u64, t: u64| emit_progress(app, id, stage, d, t);
                    forge::install(&meta, &java_bin, &client_jar, loader, &instance.game_version, &loader_version, &report).await?
                }
            };
            if let Some(parent) = profile.inherits_from.as_deref().filter(|p| *p != vanilla.id) {
                return Err(tr!(
                    "{} {loader_version} ist für Minecraft {parent}, die Instanz ist aber {}.", "{} {loader_version} is for Minecraft {parent}, but the instance is {}.",
                    loader.label(),
                    vanilla.id
                ));
            }
            // Forge/NeoForge for 1.13+ (they use the new `arguments` format) patch their own game jar.
            let own_game_jar = matches!(loader, Loader::Forge | Loader::NeoForge) && profile.arguments.is_some();
            let mut merged = mojang::merge(&vanilla, profile);
            merged.skip_client_jar = own_game_jar;
            merged
        }
    };
    // A loader may ask for a different Java than vanilla (rare). Instant if it's already installed.
    let java_bin = if instance.loader == Loader::Vanilla { java_bin } else { ensure_java(app, id, &meta, &version).await? };

    // 4. Game files
    emit_progress(app, id, &tr!("Prüfe Spieldateien …", "Checking game files …"), 0, 0);
    let libs = mojang::resolve_libraries(&version, &meta);
    let assets = mojang::prepare_assets(&version, &meta, &game_dir).await?;
    let logging = mojang::logging_job(&version, &meta);
    let mut jobs = libs.jobs.clone();
    jobs.extend(assets.jobs.iter().cloned());
    if let Some((job, _)) = &logging {
        jobs.push(job.clone());
    }
    download::fetch_all(jobs, |done, total| emit_progress(app, id, &tr!("Lade Spieldateien …", "Loading game files …"), done, total)).await?;
    mojang::apply_asset_copies(&assets.copies)?;

    // 5. Natives
    emit_progress(app, id, &tr!("Entpacke Bibliotheken …", "Unpacking libraries …"), 0, 0);
    let natives_dir = meta.join("natives").join(&version.id);
    mojang::extract_natives(&libs.native_jars, &natives_dir)?;

    // 6. Command line
    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = libs.classpath.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep);
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", account.name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", account.access_token.clone()),
        ("auth_session", account.access_token.clone()),
        ("auth_xuid", "0".into()),
        ("clientid", crate::auth::CLIENT_ID.to_string()),
        ("user_type", account.user_type.into()),
        ("user_properties", "{}".into()),
        ("version_name", version.profile_id.clone().unwrap_or_else(|| version.id.clone())),
        ("version_type", version.kind.clone()),
        ("game_directory", s(&game_dir)),
        ("assets_root", s(&assets.root)),
        ("game_assets", s(&assets.game_assets)),
        ("assets_index_name", version.asset_index.id.clone()),
        ("natives_directory", s(&natives_dir)),
        ("library_directory", s(&meta.join("libraries"))),
        ("classpath_separator", sep.into()),
        ("classpath", classpath),
        ("launcher_name", "Kubiq".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
    ]);
    emit_progress(app, id, &tr!("Bereite Schnellstart vor …", "Preparing quick start …"), 0, 0);
    let mut args = build_args(&version, &vars, instance.memory_mb.unwrap_or(settings.memory_mb), logging.map(|(_, a)| a), instance.jvm_args.as_deref());
    // Own window size (Einstellungen → Spielfenster). Minecraft reads --width/--height in every
    // version; the version JSON's own resolution arguments stay off, so there are no doubles.
    if settings::valid_window_size(settings.window_width, settings.window_height) && settings.window_width > 0 {
        args.extend(["--width".into(), settings.window_width.to_string(), "--height".into(), settings.window_height.to_string()]);
    }
    // Faster JVM start: Mojang's runtimes lack the default class archive normal JDKs ship with;
    // create it once so Java maps its own classes instead of loading them one by one.
    // (Not -XX:+AutoCreateSharedArchive: with Fabric's class loader the game hung before its
    // first log line, tested 2026-12-09.)
    crate::java::ensure_class_archive(&java_bin).await;
    Ok((java_bin, args, game_dir))
}

/// Tauri command: prepares and starts an instance. Returns as soon as the game process
/// is started (or preparing failed); the rest is reported through events.
#[tauri::command]
pub async fn launch_instance(app: AppHandle, id: String) -> Result<(), String> {
    start_game(app, id, false).await
}

/// Starts a game. `hidden` = Schnellstart: the window stays invisible until show_client().
async fn start_game(app: AppHandle, id: String, hidden: bool) -> Result<(), String> {
    let cache = app.state::<VersionCache>();
    let running = app.state::<Running>();
    let instance = instances::load(&app, &id)?;
    if !running.start(&id) {
        return Err(tr!("Diese Instanz läuft schon.", "This instance is already running."));
    }
    if hidden {
        // A leftover signal from last time would show the window right away.
        let _ = std::fs::remove_file(show_signal(&paths::instances_dir(&app)?.join(&id).join("minecraft")));
        app.state::<Hidden>().0.lock().unwrap().insert(id.clone(), 0);
    }
    // A hidden start stays invisible in the UI ("warm" once Java runs).
    let fail = |app: &AppHandle, msg: Option<String>| {
        let was_hidden = app.state::<Hidden>().0.lock().unwrap().remove(&id).is_some();
        emit_state(app, &id, if was_hidden { "stopped" } else { "failed" }, None, if was_hidden { None } else { msg });
    };
    if !hidden {
        emit_state(&app, &id, "preparing", None, None);
    }
    *LAUNCH_T0.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), String::new()));

    // Files the modpack could only link to (config/missing_mods_checker.json, e.g. Better MC):
    // fetch them from CurseForge before the scan below, so they get scanned too. Nothing
    // missing = no network at all. A failure isn't fatal, the pack then shows its own window.
    if instance.loader != Loader::Vanilla {
        if let Ok(dir) = instances::game_dir(&app, &id) {
            if dir.join("config").join("missing_mods_checker.json").exists() {
                emit_progress(&app, &id, &tr!("Lade fehlende Modpack-Dateien …", "Loading missing modpack files …"), 0, 0);
                match crate::curseforge::fetch_pack_missing(&dir).await {
                    Ok(r) if !r.fetched.is_empty() || !r.blocked.is_empty() => {
                        let line = format!("[Kubiq] Modpack files from CurseForge: {} loaded, not allowed by the author: {}", r.fetched.len(), r.blocked.join(", "));
                        let _ = app.emit("game-log", GameLog { instance_id: &id, line: &line });
                    }
                    Err(e) => {
                        let line = format!("[Kubiq] Could not load missing modpack files: {e}");
                        let _ = app.emit("game-log", GameLog { instance_id: &id, line: &line });
                    }
                    _ => {}
                }
            }
        }
    }

    // Security check first: a mod with known malware must never run. (Cached per file,
    // so this is quick after the first time.)
    if instance.loader != Loader::Vanilla {
        emit_progress(&app, &id, &tr!("Prüfe Mods auf Schadsoftware …", "Scanning mods for malware …"), 0, 0);
        if let Ok(report) = crate::security::scan_instance(&app, &id).await {
            if let Some(bad) = report.findings.iter().find(|f| f.level == crate::security::Level::Danger) {
                running.finish(&id);
                let msg = tr!(
                    "Start blockiert: {} enthält Schadsoftware ({}). Lösche die Datei und prüfe den PC mit einem Virenscanner.", "Start blocked: {} contains malware ({}). Delete the file and check your PC with a virus scanner.",
                    bad.file_name, bad.text
                );
                fail(&app, Some(msg.clone()));
                return Err(msg);
            }
        }
    }

    // Optional world backups (setting), only for real starts: a hidden Schnellstart preload
    // would back up worlds nobody is about to play.
    if !hidden && settings::load(&app).backup_before_play {
        emit_progress(&app, &id, &tr!("Sichere Welten …", "Backing up worlds …"), 0, 0);
        let (a2, id2) = (app.clone(), id.clone());
        let _ = tokio::task::spawn_blocking(move || crate::worlds::auto_backup_all(&a2, &id2)).await;
    }

    let prepared = prepare(&app, &cache, &instance).await;
    let (java_bin, mut args, game_dir) = match prepared {
        Ok(p) => p,
        Err(e) => {
            running.finish(&id);
            fail(&app, Some(e.clone()));
            return Err(e);
        }
    };
    if hidden {
        args.insert(2, format!("-Dkubiq.prewarm={}", show_signal(&game_dir).display()));
    }

    let mut command = tokio::process::Command::new(&java_bin);
    command
        .args(&args)
        .current_dir(&game_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    time_stage("Java gestartet");
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            running.finish(&id);
            let msg = tr!("Java konnte nicht gestartet werden: {e}", "Java could not be started: {e}");
            fail(&app, Some(msg.clone()));
            return Err(msg);
        }
    };

    // Windows scheduling: above-normal priority (+ fast cores on hybrid CPUs) while playing,
    // below normal while waiting hidden. See procboost.rs.
    let boost = crate::procboost::apply(child.id().unwrap_or(0), if hidden { crate::procboost::Mode::Background } else { crate::procboost::Mode::Playing });
    if !boost.is_empty() {
        let _ = app.emit("game-log", GameLog { instance_id: &id, line: &format!("[Kubiq] {boost}") });
    }

    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    if let Some(slot) = running.0.lock().unwrap().get_mut(&id) {
        *slot = Some(stop_tx);
    }
    let still_hidden = hidden && {
        let state = app.state::<Hidden>();
        let mut map = state.0.lock().unwrap();
        // show_client() may already have been called while we were preparing.
        match map.get_mut(&id) {
            Some(pid) => {
                *pid = child.id().unwrap_or(0);
                true
            }
            None => false,
        }
    };
    if still_hidden {
        emit_state(&app, &id, "warm", None, None);
    } else {
        instances::mark_played(&app, &id);
        emit_state(&app, &id, "running", None, None);
    }

    // Mod loaders that refuse the mod set don't exit: Fabric/Quilt open their own error window
    // and Forge/NeoForge an error screen, and the game just waits (often hidden behind Kubiq).
    // When the log says so, we close the game ourselves and treat it as a crash, so our crash
    // dialog shows up with the explanation and the "fix everything" button.
    let (load_failed_tx, mut load_failed_rx) = tokio::sync::mpsc::channel::<()>(1);

    // Forward stdout and stderr line by line to the UI.
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                   child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
        .into_iter()
        .flatten()
    {
        let app = app.clone();
        let id = id.clone();
        let load_failed_tx = load_failed_tx.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            let mut parser = LogParser::default();
            while let Ok(Some(raw)) = lines.next_line().await {
                for line in parser.push(&raw) {
                    if is_load_failure(&line) {
                        let _ = load_failed_tx.try_send(());
                    }
                    crate::stats::note_log_line(&id, &line);
                    let _ = app.emit("game-log", GameLog { instance_id: &id, line: &line });
                }
            }
        });
    }

    // Wait in the background until the game closes – or the player presses "Beenden erzwingen".
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        drop(load_failed_tx); // only the log readers keep a sender
        let (status, killed, load_failed) = tokio::select! {
            status = child.wait() => (status, false, false),
            _ = stop_rx => {
                let _ = child.kill().await;
                (child.wait().await, true, false)
            }
            Some(()) = load_failed_rx.recv() => {
                // Give the loader a moment to finish writing its log (the crash dialog reads it).
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                let _ = child.kill().await;
                (child.wait().await, false, true)
            }
        };
        let code = status.as_ref().ok().and_then(|s| s.code());
        // A forced stop is not a crash; a refused mod set is; anything else that doesn't exit cleanly is.
        let crashed = load_failed || (!killed && !status.map(|s| s.success()).unwrap_or(false));
        if let Some(running) = app2.try_state::<Running>() {
            running.finish(&id);
        }
        // A game that ends while still hidden never bothers the player with a crash dialog.
        let was_hidden = app2.state::<Hidden>().0.lock().unwrap().remove(&id).is_some();
        if !was_hidden {
            instances::add_playtime(&app2, &id);
        }
        emit_state(&app2, &id, if crashed && !was_hidden { "crashed" } else { "stopped" }, code, None);
    });
    Ok(())
}

/// A log line that means the mod loader refused to start and is now waiting in its own error
/// window/screen. Same list as the crash search (CrashSearch.svelte LOAD_FAILED).
fn is_load_failure(line: &str) -> bool {
    const MARKERS: [&str; 10] = [
        "Incompatible mods found",       // Fabric
        "Incompatible mod set",          // Fabric (older) / Quilt
        "Mod resolution failed",         // Fabric
        "Mod loading has failed",        // Forge / NeoForge
        "Missing or unsupported mandatory dependencies", // Forge / NeoForge
        "Unsupported installed optional dependencies", // Forge: an optional mod is there, but too old (tested, Better MC 4)
        "Skipping early mod setup due to previous error", // Forge: follows any of the above
        "Failed to initialize mod containers", // Forge / NeoForge: a broken or half mod jar (tested)
        "error(s) during startup",       // REI and other mods with their own startup check ("Found 1 error(s) during startup:")
        "Skipping lifecycle event",      // Forge / NeoForge ("…, 2 errors found")
    ];
    // "Skipping lifecycle event" alone is harmless; only "…, N errors found" means it gave up.
    MARKERS.iter().any(|m| line.contains(m)) && !(line.contains("Skipping lifecycle event") && !line.contains("error"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_failures() {
        assert!(is_load_failure("[18:13:56] [main/ERROR]: Incompatible mods found!"));
        assert!(is_load_failure("[main/FATAL]: Skipping lifecycle event ENQUEUE_IMC, 2 errors found."));
        assert!(is_load_failure("[Render thread/FATAL]: Failed to initialize mod containers"));
        assert!(is_load_failure("[main/ERROR]: Missing or unsupported mandatory dependencies:"));
        assert!(is_load_failure("[main/ERROR]: Unsupported installed optional dependencies:"));
        assert!(is_load_failure("[STDERR]: Found 1 error(s) during startup:"));
        assert!(!is_load_failure("[Render thread/INFO]: Sound engine started"));
        assert!(!is_load_failure("[main/INFO]: Loading 12 mods"));
    }

    #[test]
    fn offline_uuid_matches_minecraft() {
        // Known value: offline UUID for "Notch" is b50ad385-829d-3141-a216-7e7d7539ba7f
        assert_eq!(offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }

    #[test]
    fn parses_log4j_xml() {
        let mut p = LogParser::default();
        assert_eq!(p.push("plain line"), vec!["plain line"]);
        assert!(p.push(r#"<log4j:Event logger="x" timestamp="1" level="ERROR" thread="Render thread">"#).is_empty());
        assert!(p.push("  <log4j:Message><![CDATA[Boom]]></log4j:Message>").is_empty());
        assert!(p.push("  <log4j:Throwable><![CDATA[java.lang.Error: x\n\tat a.b]]></log4j:Throwable>").is_empty());
        assert_eq!(
            p.push("</log4j:Event>"),
            vec!["[Render thread/ERROR]: Boom", "java.lang.Error: x", "\tat a.b"]
        );
    }

    #[test]
    fn substitutes_placeholders() {
        let vars = HashMap::from([("version_name", "1.21".to_string())]);
        assert_eq!(substitute("--version ${version_name}", &vars), "--version 1.21");
    }
}

/// Schnellstart: start the Kubiq Client hidden so Play only has to show the window.
/// Does nothing (false) if switched off, not set up yet, or already running.
#[tauri::command]
pub async fn prewarm_client(app: AppHandle) -> Result<bool, String> {
    let id = crate::kubiq_client::INSTANCE_ID.to_string();
    if !settings::load(&app).fast_start || app.state::<Running>().is_running(&id) || instances::load(&app, &id).is_err() {
        return Ok(false);
    }
    // Same as a normal Play: the client jar that ships with this Kubiq version.
    crate::kubiq_client::install_kubiq_client(app.clone(), id.clone()).await?;
    start_game(app, id, true).await?;
    Ok(true)
}

/// Play with Schnellstart: reveals the hidden game. False = nothing waiting, start normally.
#[tauri::command]
pub fn show_client(app: AppHandle) -> Result<bool, String> {
    let id = crate::kubiq_client::INSTANCE_ID;
    let Some(pid) = app.state::<Hidden>().0.lock().unwrap().remove(id) else {
        return Ok(false);
    };
    // Windows lets only the program in front bring a window forward. Kubiq is in front (the
    // player just clicked Play), so it hands that right to the game; otherwise the game
    // window would open behind Kubiq.
    #[cfg(windows)]
    if pid != 0 {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process_id: u32) -> i32;
        }
        // SAFETY: plain Win32 call with a process id, no pointers involved.
        unsafe {
            AllowSetForegroundWindow(pid);
        }
    }
    let boost = crate::procboost::apply(pid, crate::procboost::Mode::Playing);
    if !boost.is_empty() {
        let _ = app.emit("game-log", GameLog { instance_id: id, line: &format!("[Kubiq] {boost}") });
    }
    let game_dir = paths::instances_dir(&app)?.join(id).join("minecraft");
    std::fs::write(show_signal(&game_dir), b"show").map_err(|e| e.to_string())?;
    instances::mark_played(&app, id);
    emit_state(&app, id, "running", None, None);
    Ok(true)
}

/// Schnellstart switched off: end the hidden game.
#[tauri::command]
pub fn stop_prewarm(app: AppHandle) {
    stop_hidden(&app, crate::kubiq_client::INSTANCE_ID);
}
