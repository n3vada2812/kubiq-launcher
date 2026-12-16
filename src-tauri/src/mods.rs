//! Mods installed in an instance.
//!
//! Files live in `instances\<id>\minecraft\mods\`. Disabled mods are renamed to `*.jar.disabled`
//! (Minecraft only loads `.jar`). Next to the folder we keep `mods.json`, which remembers
//! where each file came from (Modrinth project + version), so we can show names and icons,
//! skip mods that are already there and – in stage 5 – check compatibility.
//! Jars dropped in by hand still show up, just with less information.

use crate::download::{self, Job};
use crate::instances::{self, Loader};
use crate::modrinth;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tokio::sync::Mutex;

/// Only one install/remove at a time, so two clicks can't overwrite each other's mods.json.
pub static LOCK: Mutex<()> = Mutex::const_new(());

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModEntry {
    pub file_name: String,
    pub title: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub version_number: Option<String>,
    pub icon_url: Option<String>,
    pub sha1: Option<String>,
    /// Installed automatically because another mod needs it.
    #[serde(default)]
    pub dependency: bool,
    /// CurseForge project id, for mods installed from CurseForge (curseforge.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cf_id: Option<u64>,
}

/// What the UI gets: the entry plus whether the file is currently enabled.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    #[serde(flatten)]
    pub entry: ModEntry,
    pub enabled: bool,
}

pub fn mods_dir(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    let instance = instances::load(app, instance_id)?; // also validates the id
    let dir = crate::paths::instances_dir(app)?.join(&instance.id).join("minecraft").join("mods");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn index_path(mods: &Path) -> PathBuf {
    mods.parent().unwrap_or(mods).join("mods.json")
}

pub fn read_index(mods: &Path) -> Vec<ModEntry> {
    std::fs::read_to_string(index_path(mods)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn write_index(mods: &Path, entries: &[ModEntry]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
    std::fs::write(index_path(mods), json).map_err(|e| e.to_string())
}

/// While the game runs, Windows locks the jar files: renaming/deleting would fail halfway and
/// an update could leave two versions of a mod behind. So mods only change while it's stopped.
pub fn ensure_not_running(app: &AppHandle, instance_id: &str) -> Result<(), String> {
    use tauri::Manager;
    // A game only waiting hidden for Schnellstart is simply closed (it restarts later).
    crate::launch::stop_hidden(app, instance_id);
    if app.state::<crate::launch::Running>().is_running(instance_id) {
        return Err(tr!("Das Spiel läuft gerade. Beende es zuerst, dann kannst du die Mods ändern.", "The game is running. Quit it first, then you can change the mods."));
    }
    Ok(())
}

/// A file name the UI sent us: must be a plain name inside the mods folder.
fn check_file_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") || !name.ends_with(".jar") {
        return Err(tr!("Ungültiger Dateiname.", "Invalid file name."));
    }
    Ok(())
}

/// All mods in the folder, matched with what we know from mods.json.
pub fn list(mods: &Path) -> Vec<InstalledMod> {
    let index: HashMap<String, ModEntry> = read_index(mods).into_iter().map(|e| (e.file_name.clone(), e)).collect();
    let mut out = Vec::new();
    for entry in std::fs::read_dir(mods).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (file_name, enabled) = if let Some(base) = name.strip_suffix(".disabled") {
            (base.to_string(), false)
        } else {
            (name.clone(), true)
        };
        if !file_name.ends_with(".jar") {
            continue;
        }
        let entry = index.get(&file_name).cloned().unwrap_or_else(|| ModEntry {
            title: file_name.trim_end_matches(".jar").to_string(),
            file_name: file_name.clone(),
            project_id: None,
            version_id: None,
            version_number: None,
            icon_url: None,
            sha1: None,
            dependency: false,
            cf_id: None,
        });
        out.push(InstalledMod { entry, enabled });
    }
    out.sort_by_key(|m| m.entry.title.to_lowercase());
    out
}

#[tauri::command]
pub fn list_installed_mods(app: AppHandle, instance_id: String) -> Result<Vec<InstalledMod>, String> {
    Ok(list(&mods_dir(&app, &instance_id)?))
}

#[tauri::command]
pub async fn set_mod_enabled(app: AppHandle, instance_id: String, file_name: String, enabled: bool) -> Result<(), String> {
    check_file_name(&file_name)?;
    ensure_not_running(&app, &instance_id)?;
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    let on = mods.join(&file_name);
    let off = mods.join(format!("{file_name}.disabled"));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    if from.exists() {
        std::fs::rename(&from, &to).map_err(|e| tr!("Konnte {file_name} nicht umbenennen: {e}", "Could not rename {file_name}: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_mod(app: AppHandle, instance_id: String, file_name: String) -> Result<(), String> {
    check_file_name(&file_name)?;
    ensure_not_running(&app, &instance_id)?;
    crate::snapshots::take_async(&app, &instance_id, &tr!("Vor dem Entfernen von {file_name}", "Before removing {file_name}"), false, true).await?;
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    for path in [mods.join(&file_name), mods.join(format!("{file_name}.disabled"))] {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| tr!("Konnte {file_name} nicht löschen: {e}", "Could not delete {file_name}: {e}"))?;
        }
    }
    let mut index = read_index(&mods);
    index.retain(|e| e.file_name != file_name);
    write_index(&mods, &index)
}

/// Mehrfachauswahl: switch many mods on/off at once.
#[tauri::command]
pub async fn set_mods_enabled(app: AppHandle, instance_id: String, file_names: Vec<String>, enabled: bool) -> Result<(), String> {
    for f in &file_names {
        check_file_name(f)?;
    }
    ensure_not_running(&app, &instance_id)?;
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    for f in &file_names {
        let on = mods.join(f);
        let off = mods.join(format!("{f}.disabled"));
        let (from, to) = if enabled { (off, on) } else { (on, off) };
        if from.exists() {
            std::fs::rename(&from, &to).map_err(|e| tr!("Konnte {f} nicht umbenennen: {e}", "Could not rename {f}: {e}"))?;
        }
    }
    Ok(())
}

/// Mehrfachauswahl: delete many mods with ONE snapshot before (instead of one per mod).
#[tauri::command]
pub async fn remove_mods(app: AppHandle, instance_id: String, file_names: Vec<String>) -> Result<(), String> {
    for f in &file_names {
        check_file_name(f)?;
    }
    ensure_not_running(&app, &instance_id)?;
    let label = tr!("Vor dem Entfernen von {} Mods", "Before removing {} mods", file_names.len());
    crate::snapshots::take_async(&app, &instance_id, &label, false, true).await?;
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    for f in &file_names {
        for path in [mods.join(f), mods.join(format!("{f}.disabled"))] {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| tr!("Konnte {f} nicht löschen: {e}", "Could not delete {f}: {e}"))?;
            }
        }
    }
    let mut index = read_index(&mods);
    index.retain(|e| !file_names.contains(&e.file_name));
    write_index(&mods, &index)
}

/// Works out which versions to download: the mod itself plus every required dependency
/// (and their dependencies…) that isn't installed yet. Refuses if Modrinth says the mod
/// is incompatible with something already installed.
async fn plan(
    project_id: &str,
    version_id: Option<String>,
    loader: Loader,
    game: &str,
    installed: &[ModEntry],
) -> Result<Vec<(modrinth::Version, bool)>, String> {
    let installed_projects: HashSet<&str> = installed.iter().filter_map(|e| e.project_id.as_deref()).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut incompatible = Vec::new();
    // (project id, exact version id if the dependency names one, is dependency)
    let mut queue = VecDeque::from([(Some(project_id.to_string()), version_id, false)]);

    while let Some((project, version_id, is_dep)) = queue.pop_front() {
        // Dependencies that are already installed are left alone.
        if is_dep && project.as_deref().is_some_and(|p| installed_projects.contains(p)) {
            continue;
        }
        let version = match (&version_id, &project) {
            (Some(v), _) => modrinth::version(v).await?,
            (None, Some(p)) => match modrinth::best_version(p, loader, game).await? {
                Some(v) => v,
                None => {
                    let name = modrinth::projects(&[p.clone()]).await.ok().and_then(|l| l.into_iter().next()).map(|p| p.title);
                    return Err(tr!(
                        "{} gibt es nicht für {} {game}.", "{} is not available for {} {game}.",
                        name.unwrap_or_else(|| p.clone()),
                        loader.label()
                    ));
                }
            },
            (None, None) => continue,
        };
        if !seen.insert(version.project_id.clone()) {
            continue;
        }
        if is_dep && installed_projects.contains(version.project_id.as_str()) {
            continue;
        }
        for dep in &version.dependencies {
            match dep.dependency_type.as_str() {
                "required" => queue.push_back((dep.project_id.clone(), dep.version_id.clone(), true)),
                "incompatible" => {
                    if let Some(p) = &dep.project_id {
                        if installed_projects.contains(p.as_str()) {
                            incompatible.push((version.project_id.clone(), p.clone()));
                        }
                    }
                }
                _ => {} // optional / embedded: nothing to do
            }
        }
        out.push((version, is_dep));
    }

    if !incompatible.is_empty() {
        let ids: Vec<String> = incompatible.iter().flat_map(|(a, b)| [a.clone(), b.clone()]).collect();
        let names: HashMap<String, String> =
            modrinth::projects(&ids).await.unwrap_or_default().into_iter().map(|p| (p.id, p.title)).collect();
        let name = |id: &String| names.get(id).cloned().unwrap_or_else(|| id.clone());
        let lines: Vec<String> = incompatible.iter().map(|(a, b)| tr!("{} verträgt sich nicht mit {} (schon installiert).", "{} doesn't work together with {} (already installed).", name(a), name(b))).collect();
        return Err(lines.join("\n"));
    }
    Ok(out)
}

/// "Als Datei speichern": saves the file of one Modrinth version where the player wants it
/// ("Save as" dialog, opens on the desktop), without any instance. Only Modrinth's CDN,
/// checked with the SHA-1 Modrinth lists. None = cancelled.
#[tauri::command]
pub async fn download_mod_file(app: AppHandle, version_id: String) -> Result<Option<String>, String> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let version = modrinth::version(&version_id).await?;
    let file = version.primary_file().ok_or_else(|| tr!("Version {} hat keine Datei.", "Version {} has no file.", version.version_number))?.clone();
    if !file.url.starts_with("https://cdn.modrinth.com/") {
        return Err("Unerwartete Download-Adresse.".into());
    }
    // Mods are .jar, resource packs .zip: keep the file's own type, nothing else.
    let ext = if file.filename.to_lowercase().ends_with(".zip") { "zip" } else { "jar" };
    let mut dialog = app.dialog().file().set_title(tr!("Datei speichern", "Save file")).set_file_name(&file.filename).add_filter(if ext == "zip" { "Ressourcenpaket" } else { "Mod" }, &[ext]);
    if let Ok(desktop) = app.path().desktop_dir() {
        dialog = dialog.set_directory(desktop);
    }
    let Some(mut dest) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if dest.extension().is_none_or(|e| e != ext) {
        dest.set_extension(ext);
    }
    let job = crate::download::Job { url: file.url, path: dest.clone(), sha1: Some(file.hashes.sha1), size: Some(file.size) };
    crate::download::fetch(&job).await?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

/// Start of the error text when a dry run found new problems. The UI recognizes it, asks
/// "Trotzdem installieren?" and calls again with force = true.
pub const CONFLICT_MARK: &str = "KUBIQ_CONFLICT\n";

/// Tauri command: installs a Modrinth mod (+ required dependencies) into an instance and
/// returns the newly installed mods.
///
/// Dry run first: every file is downloaded into a waiting folder and the mod check runs on
/// the instance as it WOULD be afterwards. If that adds new errors (e.g. the new mod needs a
/// library version another installed mod can't take), nothing is installed and the error
/// starts with CONFLICT_MARK, unless `force` is set (the player said "trotzdem"). `version_id` = one exact
/// Modrinth version the player picked themself (may even be for another Minecraft version);
/// without it Kubiq takes the newest version that fits the instance.
#[tauri::command]
pub async fn install_mod(app: AppHandle, instance_id: String, project_id: String, version_id: Option<String>, force: Option<bool>) -> Result<Vec<ModEntry>, String> {
    ensure_not_running(&app, &instance_id)?;
    let instance = instances::load(&app, &instance_id)?;
    if instance.loader == Loader::Vanilla {
        return Err(tr!("Vanilla-Instanzen können keine Mods laden.", "Vanilla instances can't load mods."));
    }
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    let mut index = read_index(&mods);

    let planned = plan(&project_id, version_id, instance.loader, &instance.game_version, &index).await?;

    // Names and icons for everything we're about to install.
    let ids: Vec<String> = planned.iter().map(|(v, _)| v.project_id.clone()).collect();
    let info: HashMap<String, modrinth::Project> =
        modrinth::projects(&ids).await.unwrap_or_default().into_iter().map(|p| (p.id.clone(), p)).collect();

    // 1. Download everything into the waiting folder (inside mods/, so moving is instant;
    //    the leading dot keeps Minecraft and the mod check from reading it).
    let staging = mods.join(".kubiq-install");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let result = stage_and_check(&mods, &staging, &planned, &index, &instance, &app, force.unwrap_or(false)).await;
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }

    // 2. Passed (or forced): move the files in and record them.
    let mut new_entries = Vec::new();
    for (version, is_dep) in planned {
        let file = version.primary_file().ok_or_else(|| tr!("Version {} hat keine Datei.", "Version {} has no file.", version.version_number))?;
        std::fs::rename(staging.join(&file.filename), mods.join(&file.filename)).map_err(|e| format!("{}: {e}", file.filename))?;

        // Replace an older file of the same mod.
        if let Some(old) = index.iter().find(|e| e.project_id.as_deref() == Some(&version.project_id) && e.file_name != file.filename) {
            let _ = std::fs::remove_file(mods.join(&old.file_name));
            let _ = std::fs::remove_file(mods.join(format!("{}.disabled", old.file_name)));
        }
        index.retain(|e| e.project_id.as_deref() != Some(&version.project_id) && e.file_name != file.filename);

        let project = info.get(&version.project_id);
        let entry = ModEntry {
            file_name: file.filename.clone(),
            title: project.map(|p| p.title.clone()).unwrap_or_else(|| file.filename.clone()),
            project_id: Some(version.project_id.clone()),
            version_id: Some(version.id.clone()),
            version_number: Some(version.version_number.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
            sha1: Some(file.hashes.sha1.clone()),
            dependency: is_dep,
            cf_id: None,
        };
        index.push(entry.clone());
        write_index(&mods, &index)?; // save after every file, so a failure halfway keeps what worked
        new_entries.push(entry);
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(new_entries)
}

/// Downloads the planned files into `staging` and compares the mod check before and after.
/// Err(CONFLICT_MARK + lines) if new errors appear and `force` is false.
async fn stage_and_check(
    mods: &Path,
    staging: &Path,
    planned: &[(modrinth::Version, bool)],
    index: &[ModEntry],
    instance: &instances::Instance,
    app: &AppHandle,
    force: bool,
) -> Result<(), String> {
    let mut staged = Vec::new();
    for (version, _) in planned {
        let file = version.primary_file().ok_or_else(|| tr!("Version {} hat keine Datei.", "Version {} has no file.", version.version_number))?;
        check_file_name(&file.filename)?;
        let path = staging.join(&file.filename);
        download::fetch(&Job { url: file.url.clone(), path: path.clone(), sha1: Some(file.hashes.sha1.clone()), size: Some(file.size) }).await?;
        staged.push((version.project_id.clone(), file.filename.clone(), path));
    }
    if force {
        return Ok(());
    }
    let java = crate::compat::instance_java(&crate::paths::meta_dir(app)?, &instance.game_version);
    // The modpack's Fabric dependency overrides apply to the new files too (compat::apply_fabric_overrides).
    let overrides = crate::compat::fabric_overrides(mods, instance.loader);
    let check = |jars: &[crate::compat::JarInfo]| {
        let mut jars = jars.to_vec();
        if let Some(o) = &overrides {
            crate::compat::apply_fabric_overrides(&mut jars, o);
        }
        crate::compat::check(instance.loader, &instance.game_version, instance.loader_version.as_deref(), java, &jars)
    };
    let before_jars = crate::compat::scan(mods);
    // Files that the install replaces: older versions of the same mods, and same-named files.
    let replaced: HashSet<String> = staged
        .iter()
        .flat_map(|(project, name, _)| {
            index.iter().filter(move |e| e.project_id.as_deref() == Some(project.as_str())).map(|e| e.file_name.clone()).chain(std::iter::once(name.clone()))
        })
        .collect();
    let mut trial: Vec<crate::compat::JarInfo> = before_jars.iter().filter(|j| !replaced.contains(&j.file_name)).cloned().collect();
    for (_, name, path) in &staged {
        let meta = std::fs::File::open(path).map(|f| crate::modmeta::read_jar(std::io::BufReader::new(f))).unwrap_or_default();
        trial.push(crate::compat::JarInfo { file_name: name.clone(), enabled: true, meta });
    }
    let before = error_texts(&check(&before_jars));
    let mut new: Vec<String> = error_texts(&check(&trial)).difference(&before).cloned().collect();
    if new.is_empty() {
        return Ok(());
    }
    new.sort();
    new.truncate(5);
    Err(format!("{CONFLICT_MARK}{}", new.join("\n")))
}

// ───────────────────────── Find a missing mod by its id ─────────────────────────

/// "terrablender", "The Twilight Forest", "FTB Quests (Forge)", "balm-fabric" → comparable
/// keys: lowercase letters and digits only, without a leading "the" and a trailing loader name.
fn mod_key(s: &str) -> String {
    // "Roughly Enough Items (REI)", "FTB Quests (NeoForge)": the part in brackets is extra.
    let mut plain = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let mut k: String = plain.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if let Some(rest) = k.strip_prefix("the").filter(|r| r.len() > 3) {
        k = rest.to_string();
    }
    for suffix in ["neoforge", "forge", "fabric", "quilt"] {
        if let Some(rest) = k.strip_suffix(suffix).filter(|r| r.len() > 2) {
            k = rest.to_string();
            break;
        }
    }
    k
}

/// The mod check only knows a missing mod by the id other mods ask for ("temporalapi"), and its
/// guess for the Modrinth slug is often wrong ("temporal-api", "balm" instead of "balm-fabric"),
/// or the mod is only on CurseForge (FTB Quests, Twilight Forest in Better MC). This finds the
/// real project: the id as slug first, then a search on Modrinth, then on CurseForge, and only
/// accepts a hit whose slug or name is the same word. Returns a Modrinth project id or "cf:<id>".
#[tauri::command]
pub async fn resolve_mod(app: AppHandle, instance_id: String, mod_id: String) -> Result<String, String> {
    let instance = instances::load(&app, &instance_id)?;
    let (loader, game) = (instance.loader, instance.game_version.as_str());
    // 1. Straight away: a slug or project id that has a version for this instance.
    let dashed = mod_id.replace('_', "-");
    let mut direct = vec![crate::compat::modrinth_slug(&mod_id), mod_id.clone(), dashed.clone()];
    for suffix in ["-fabric", "-forge", "-neoforge", "-quilt"] {
        if let Some(base) = dashed.strip_suffix(suffix) {
            direct.push(base.to_string());
        }
    }
    // Libraries glue "lib"/"api" to their id, while the slug has a dash ("puzzleslib" →
    // "puzzles-lib", "yungsapi" → "yungs-api"), or only the slug has it ("owo" → "owo-lib").
    // Modrinth's search can't split glued words, so these are tried directly.
    for end in ["lib", "api"] {
        match dashed.strip_suffix(end).filter(|b| b.len() >= 3 && !b.ends_with('-')) {
            Some(base) => direct.push(format!("{base}-{end}")),
            None => direct.push(format!("{dashed}-{end}")),
        }
    }
    let mut seen = HashSet::new();
    direct.retain(|s| seen.insert(s.clone()));
    for slug in &direct {
        if let Ok(Some(v)) = modrinth::best_version(slug, loader, game).await {
            return Ok(v.project_id);
        }
    }
    // 2. Search, but only take a hit that is clearly the same mod.
    // A trailing "api"/"lib" is often only in one of the two ("architectury" vs "Architectury API",
    // "owo" vs "owo-lib"), so that counts as the same too.
    let bare = |k: String| -> String {
        ["api", "lib"].iter().find_map(|s| k.strip_suffix(s).filter(|r| r.len() >= 3).map(String::from)).unwrap_or(k)
    };
    let want = bare(mod_key(&mod_id));
    let same = |slug: &str, title: &str| bare(mod_key(slug)) == want || bare(mod_key(title)) == want;
    // Search words: the readable name ("ftbquests" → "FTB Quests", the search finds nothing for
    // the glued id) and the id with spaces.
    let mut queries = vec![crate::compat::missing_name(&mod_id), mod_id.replace(['-', '_'], " ")];
    queries.dedup_by_key(|q| q.to_lowercase());
    for q in &queries {
        if let Ok(found) = modrinth::search(q, Some(loader), Some(game), "relevance", 0).await {
            if let Some(hit) = found.hits.iter().find(|h| same(&h.slug, &h.title)) {
                return Ok(hit.project_id.clone());
            }
        }
    }
    if crate::curseforge::curseforge_available() {
        let loader_name = format!("{loader:?}").to_lowercase();
        for q in &queries {
            let found = crate::curseforge::curseforge_search("mod".into(), q.clone(), Some(game.to_string()), Some(loader_name.clone()), "popularity".into(), 0).await;
            if let Some(hit) = found.ok().and_then(|f| f.hits.into_iter().find(|h| same(&h.slug, &h.title))) {
                return Ok(hit.project_id);
            }
        }
    }
    Err(tr!(
        "Kubiq hat „{mod_id}“ für {} {game} weder auf Modrinth noch auf CurseForge gefunden.",
        "Kubiq couldn't find \"{mod_id}\" for {} {game} on Modrinth or CurseForge.",
        loader.label()
    ))
}

// ───────────────────────── Identify unknown jars ─────────────────────────

/// The file on disk for a mod: `x.jar`, or `x.jar.disabled` if it's switched off.
fn file_on_disk(mods: &Path, file_name: &str) -> PathBuf {
    let on = mods.join(file_name);
    if on.exists() { on } else { mods.join(format!("{file_name}.disabled")) }
}

/// Fills in mods.json for jars we know nothing about yet (copied from another launcher,
/// dropped in by hand, unpacked from a modpack) by asking Modrinth which mod each file is.
/// Afterwards they have names, icons and can be updated. Files Modrinth doesn't know stay "manual".
/// Caller must hold `LOCK`.
pub async fn identify(mods: &Path) -> Result<usize, String> {
    let mut index = read_index(mods);
    // CurseForge mods are known too: they get their updates from CurseForge.
    let known: HashSet<String> = index.iter().filter(|e| e.project_id.is_some() || e.cf_id.is_some()).map(|e| e.file_name.clone()).collect();
    let mut todo: Vec<(String, String)> = Vec::new(); // (file name, sha1)
    for m in list(mods) {
        if known.contains(&m.entry.file_name) {
            continue;
        }
        if let Ok(bytes) = tokio::fs::read(file_on_disk(mods, &m.entry.file_name)).await {
            todo.push((m.entry.file_name.clone(), download::sha1_hex(&bytes)));
        }
    }
    if todo.is_empty() {
        return Ok(0);
    }
    let hashes: Vec<String> = todo.iter().map(|(_, h)| h.clone()).collect();
    let found = modrinth::versions_by_hash(&hashes).await?;
    let ids: Vec<String> = found.values().map(|v| v.project_id.clone()).collect::<HashSet<_>>().into_iter().collect();
    let info: HashMap<String, modrinth::Project> =
        modrinth::projects(&ids).await.unwrap_or_default().into_iter().map(|p| (p.id.clone(), p)).collect();

    let mut count = 0;
    for (file_name, sha1) in todo {
        let Some(version) = found.get(&sha1) else { continue };
        let project = info.get(&version.project_id);
        index.retain(|e| e.file_name != file_name);
        index.push(ModEntry {
            file_name: file_name.clone(),
            title: project.map(|p| p.title.clone()).unwrap_or_else(|| file_name.trim_end_matches(".jar").to_string()),
            project_id: Some(version.project_id.clone()),
            version_id: Some(version.id.clone()),
            version_number: Some(version.version_number.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
            sha1: Some(sha1),
            dependency: false,
            cf_id: None,
        });
        count += 1;
    }
    write_index(mods, &index)?;
    Ok(count)
}

// ───────────────────────── Updates ─────────────────────────

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    pub file_name: String,
    pub title: String,
    pub current: Option<String>,
    pub new_version: String,
    /// The new version's release notes (Markdown, cut to 4000 characters), if the author wrote any.
    pub changelog: Option<String>,
}

/// A newer file for an installed mod, from Modrinth or CurseForge.
struct Candidate {
    entry: ModEntry,
    version_id: String,
    version_number: String,
    file_name: String,
    url: String,
    sha1: Option<String>,
    size: u64,
    changelog: Option<String>,
}

/// Modrinth mods plus CurseForge mods (each asked on its own, 8 at a time).
async fn newer_versions(mods: &Path, loader: Loader, game: &str) -> Result<Vec<Candidate>, String> {
    use futures::StreamExt;
    let mut out: Vec<Candidate> = newer_modrinth(mods, loader, game)
        .await?
        .into_iter()
        .filter_map(|(entry, v)| {
            let file = v.primary_file()?.clone();
            Some(Candidate {
                entry,
                version_id: v.id.clone(),
                version_number: v.version_number.clone(),
                file_name: file.filename,
                url: file.url,
                sha1: Some(file.hashes.sha1),
                size: file.size,
                changelog: v.changelog.clone(),
            })
        })
        .collect();
    let cf: Vec<ModEntry> = list(mods).into_iter().map(|m| m.entry).filter(|e| e.project_id.is_none() && e.cf_id.is_some()).collect();
    let game = game.to_string();
    let found: Vec<Candidate> = futures::stream::iter(cf.into_iter().map(|entry| {
        let game = game.clone();
        async move {
            let current = entry.version_id.as_deref().and_then(|v| v.strip_prefix("cf:")).and_then(|v| v.parse().ok());
            let u = crate::curseforge::newer_file(entry.cf_id?, current, &game, loader).await?;
            Some(Candidate {
                entry,
                version_id: format!("cf:{}", u.file_id),
                version_number: u.display_name,
                file_name: u.file_name,
                url: u.url,
                sha1: u.sha1,
                size: u.size,
                changelog: None,
            })
        }
    }))
    .buffer_unordered(8)
    .filter_map(|c| async move { c })
    .collect()
    .await;
    out.extend(found);
    Ok(out)
}

/// For every Modrinth mod in the folder: the newest fitting version, if it's different from the
/// installed one. Alpha versions are skipped (too likely to break a working pack).
async fn newer_modrinth(mods: &Path, loader: Loader, game: &str) -> Result<Vec<(ModEntry, modrinth::Version)>, String> {
    let mut entries = Vec::new();
    for m in list(mods) {
        if m.entry.project_id.is_none() {
            continue;
        }
        let sha1 = match &m.entry.sha1 {
            Some(h) => h.clone(),
            None => match tokio::fs::read(file_on_disk(mods, &m.entry.file_name)).await {
                Ok(bytes) => download::sha1_hex(&bytes),
                Err(_) => continue,
            },
        };
        entries.push((m.entry, sha1));
    }
    let hashes: Vec<String> = entries.iter().map(|(_, h)| h.clone()).collect();
    let latest = modrinth::latest_by_hash(&hashes, loader, game).await?;
    let mut out = Vec::new();
    for (entry, sha1) in entries {
        let Some(v) = latest.get(&sha1) else { continue };
        let same_file = v.primary_file().is_some_and(|f| f.hashes.sha1.eq_ignore_ascii_case(&sha1));
        if same_file || entry.version_id.as_deref() == Some(v.id.as_str()) || v.version_type == "alpha" {
            continue;
        }
        out.push((entry, v.clone()));
    }
    Ok(out)
}

/// Tauri command: which mods have a newer version? (Also identifies unknown jars first.)
#[tauri::command]
pub async fn check_updates(app: AppHandle, instance_id: String) -> Result<Vec<ModUpdate>, String> {
    let instance = instances::load(&app, &instance_id)?;
    if instance.loader == Loader::Vanilla {
        return Ok(Vec::new());
    }
    let mods = mods_dir(&app, &instance_id)?;
    let _guard = LOCK.lock().await;
    identify(&mods).await?;
    let found = newer_versions(&mods, instance.loader, &instance.game_version).await?;
    Ok(found
        .into_iter()
        .map(|c| ModUpdate {
            file_name: c.entry.file_name,
            title: c.entry.title,
            current: c.entry.version_number,
            new_version: c.version_number,
            changelog: c.changelog.map(|c| c.trim().chars().take(4000).collect::<String>()).filter(|c| !c.is_empty()),
        })
        .collect())
}

/// An update that was held back because it would break the pack.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedUpdate {
    pub title: String,
    pub new_version: String,
    /// The first new error the mod check found with this update.
    pub reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOutcome {
    pub updated: usize,
    pub skipped: Vec<SkippedUpdate>,
}

/// Error texts of a mod check: the "fingerprint" of what is broken right now.
fn error_texts(reports: &[crate::compat::ModReport]) -> HashSet<String> {
    reports
        .iter()
        .flat_map(|r| &r.problems)
        .filter(|p| matches!(p.level, crate::compat::Level::Error))
        .map(|p| p.text.clone())
        .collect()
}

/// Tauri command: the smart update assistant. Updates the given mods (by file name), but
/// each one only if the mod check finds no NEW error with it (e.g. the new version needs a
/// newer Fabric API that isn't there). Those are held back and reported. Switched-off mods
/// stay switched off. A snapshot is taken first, so everything can be undone anyway.
#[tauri::command]
pub async fn update_mods(app: AppHandle, instance_id: String, file_names: Vec<String>) -> Result<UpdateOutcome, String> {
    ensure_not_running(&app, &instance_id)?;
    let instance = instances::load(&app, &instance_id)?;
    // Time machine: if an update breaks the pack anyway, one click brings the old mods back.
    crate::snapshots::take_async(&app, &instance_id, "Vor dem Update", false, true).await?;
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    let found = newer_versions(&mods, instance.loader, &instance.game_version).await?;
    let java = crate::compat::instance_java(&crate::paths::meta_dir(&app)?, &instance.game_version);
    let overrides = crate::compat::fabric_overrides(&mods, instance.loader);
    let check = |jars: &[crate::compat::JarInfo]| {
        let mut jars = jars.to_vec();
        if let Some(o) = &overrides {
            crate::compat::apply_fabric_overrides(&mut jars, o);
        }
        crate::compat::check(instance.loader, &instance.game_version, instance.loader_version.as_deref(), java, &jars)
    };

    // New files are downloaded here first and only moved into mods once they passed the check.
    let staging = mods.join(".kubiq-update");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;

    let mut jars = crate::compat::scan(&mods);
    let mut known_errors = error_texts(&check(&jars));
    let mut index = read_index(&mods);
    let mut outcome = UpdateOutcome { updated: 0, skipped: Vec::new() };

    for c in found.into_iter().filter(|c| file_names.contains(&c.entry.file_name)) {
        let old = c.entry;
        check_file_name(&c.file_name)?;
        let staged = staging.join(&c.file_name);
        download::fetch(&Job { url: c.url.clone(), path: staged.clone(), sha1: c.sha1.clone(), size: Some(c.size) }).await?;

        // Try it: the jar list as it would be with the new version instead of the old one.
        let was_enabled = mods.join(&old.file_name).exists();
        let meta = std::fs::File::open(&staged).map(|f| crate::modmeta::read_jar(std::io::BufReader::new(f))).unwrap_or_default();
        let mut trial: Vec<crate::compat::JarInfo> = jars.iter().filter(|j| j.file_name != old.file_name).cloned().collect();
        trial.push(crate::compat::JarInfo { file_name: c.file_name.clone(), enabled: was_enabled, meta });
        let errors = error_texts(&check(&trial));
        if let Some(new_error) = errors.difference(&known_errors).next() {
            outcome.skipped.push(SkippedUpdate {
                title: old.title.clone(),
                new_version: c.version_number.clone(),
                reason: new_error.clone(),
            });
            let _ = std::fs::remove_file(&staged);
            continue;
        }

        // Passed: swap the files.
        let _ = std::fs::remove_file(mods.join(&old.file_name));
        let _ = std::fs::remove_file(mods.join(format!("{}.disabled", old.file_name)));
        let target = if was_enabled { mods.join(&c.file_name) } else { mods.join(format!("{}.disabled", c.file_name)) };
        std::fs::rename(&staged, &target).map_err(|e| format!("{}: {e}", c.file_name))?;
        index.retain(|e| e.file_name != old.file_name && e.file_name != c.file_name);
        index.push(ModEntry {
            file_name: c.file_name.clone(),
            version_id: Some(c.version_id.clone()),
            version_number: Some(c.version_number.clone()),
            sha1: c.sha1.clone(),
            ..old
        });
        write_index(&mods, &index)?; // after every file, so a network error halfway keeps what worked
        jars = trial;
        known_errors = errors;
        outcome.updated += 1;
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::{check_file_name, mod_key};

    #[test]
    fn mod_keys_match_real_projects() {
        assert_eq!(mod_key("temporalapi"), mod_key("temporal-api"));
        assert_eq!(mod_key("balm-fabric"), mod_key("balm"));
        assert_eq!(mod_key("twilightforest"), mod_key("The Twilight Forest"));
        assert_eq!(mod_key("ftbquests"), mod_key("FTB Quests (Forge)"));
        assert_ne!(mod_key("ftbquests"), mod_key("ftb-library-forge"));
        // Short names are left alone ("the" and "fabric" alone are not stripped to nothing).
        assert_eq!(mod_key("fabric"), "fabric");
        assert_eq!(mod_key("Roughly Enough Items (REI)"), "roughlyenoughitems");
    }

    #[test]
    fn rejects_unsafe_file_names() {
        assert!(check_file_name("sodium-0.6.jar").is_ok());
        assert!(check_file_name("../evil.jar").is_err());
        assert!(check_file_name("a\\b.jar").is_err());
        assert!(check_file_name("notes.txt").is_err());
    }
}

/// Result of dropping .jar files onto an instance.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAdd {
    pub added: Vec<String>,
    /// "file: reason" for every file that was not copied.
    pub skipped: Vec<String>,
}

/// .jar files dragged from Explorer onto an instance: copied into its mods folder after the
/// malware scan (security.rs), then identified on Modrinth where possible (name, icon,
/// updates). The paths come from Windows' drag and drop, i.e. from the user's own hand.
/// A file with the same name is not overwritten.
#[tauri::command]
pub async fn add_local_mods(app: AppHandle, instance_id: String, paths: Vec<String>) -> Result<LocalAdd, String> {
    ensure_not_running(&app, &instance_id)?;
    let instance = instances::load(&app, &instance_id)?;
    if instance.loader == Loader::Vanilla {
        return Err(tr!("Vanilla-Instanzen können keine Mods laden.", "Vanilla instances can't load mods."));
    }
    let _guard = LOCK.lock().await;
    let mods = mods_dir(&app, &instance_id)?;
    tokio::fs::create_dir_all(&mods).await.map_err(|e| e.to_string())?;
    let mut out = LocalAdd { added: Vec::new(), skipped: Vec::new() };
    for p in paths {
        let path = PathBuf::from(&p);
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        if !name.to_lowercase().ends_with(".jar") {
            out.skipped.push(tr!("{name}: keine .jar-Datei", "{name}: not a .jar file"));
            continue;
        }
        if file_on_disk(&mods, &name).exists() {
            out.skipped.push(tr!("{name}: schon da", "{name}: already there"));
            continue;
        }
        let bytes = match tokio::fs::read(&path).await {
            Ok(b) if b.len() <= 300 * 1024 * 1024 => b,
            Ok(_) => { out.skipped.push(tr!("{name}: zu groß", "{name}: too big")); continue; }
            Err(e) => { out.skipped.push(format!("{name}: {e}")); continue; }
        };
        // Same check as before every modded launch: known malware markers block the file.
        if let Some((_, why)) = crate::security::scan_jar(&bytes, 0).into_iter().find(|(l, _)| matches!(l, crate::security::Level::Danger)) {
            out.skipped.push(tr!("{name}: blockiert ({why})", "{name}: blocked ({why})"));
            continue;
        }
        tokio::fs::write(mods.join(&name), &bytes).await.map_err(|e| e.to_string())?;
        out.added.push(name);
    }
    if !out.added.is_empty() {
        let _ = identify(&mods).await; // offline is fine: then they stay "manual"
    }
    Ok(out)
}

// ───────────────────────── Mod profiles ─────────────────────────
// "PvP", "Bauen" …: a saved on/off state of the mods. Applying one switches every mod it
// knows to its saved state; mods added after saving keep their current state.
// Stored next to instance.json (outside minecraft/, so exports never pick it up).

#[derive(Serialize, Deserialize, Default, Clone)]
struct ModProfile {
    on: Vec<String>,
    off: Vec<String>,
}

type Profiles = std::collections::BTreeMap<String, ModProfile>;

fn profiles_file(app: &AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    instances::game_dir(app, instance_id)?; // validates the id
    Ok(crate::paths::instances_dir(app)?.join(instance_id).join("mod-profiles.json"))
}

fn read_profiles(app: &AppHandle, instance_id: &str) -> Profiles {
    profiles_file(app, instance_id)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn profile_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 40 {
        return Err(tr!("Der Name muss 1 bis 40 Zeichen lang sein.", "The name must be 1 to 40 characters long."));
    }
    Ok(n.to_string())
}

#[tauri::command]
pub fn list_mod_profiles(app: AppHandle, instance_id: String) -> Result<Vec<String>, String> {
    Ok(read_profiles(&app, &instance_id).into_keys().collect())
}

/// Saves which mods are on and off right now under `name` (replaces a profile of that name).
#[tauri::command]
pub async fn save_mod_profile(app: AppHandle, instance_id: String, name: String) -> Result<(), String> {
    let name = profile_name(&name)?;
    let _guard = LOCK.lock().await;
    let mods = list(&mods_dir(&app, &instance_id)?);
    let profile = ModProfile {
        on: mods.iter().filter(|m| m.enabled).map(|m| m.entry.file_name.clone()).collect(),
        off: mods.iter().filter(|m| !m.enabled).map(|m| m.entry.file_name.clone()).collect(),
    };
    let mut all = read_profiles(&app, &instance_id);
    all.insert(name, profile);
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(profiles_file(&app, &instance_id)?, text).map_err(|e| e.to_string())
}

/// Switches the mods to the saved state. Files that no longer exist are skipped.
#[tauri::command]
pub async fn apply_mod_profile(app: AppHandle, instance_id: String, name: String) -> Result<(), String> {
    let profile = read_profiles(&app, &instance_id)
        .remove(name.trim())
        .ok_or_else(|| tr!("Dieses Profil gibt es nicht mehr.", "This profile no longer exists."))?;
    let on: Vec<String> = profile.on.into_iter().filter(|f| check_file_name(f).is_ok()).collect();
    let off: Vec<String> = profile.off.into_iter().filter(|f| check_file_name(f).is_ok()).collect();
    set_mods_enabled(app.clone(), instance_id.clone(), on, true).await?;
    set_mods_enabled(app, instance_id, off, false).await
}

#[tauri::command]
pub fn delete_mod_profile(app: AppHandle, instance_id: String, name: String) -> Result<(), String> {
    let mut all = read_profiles(&app, &instance_id);
    all.remove(name.trim());
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(profiles_file(&app, &instance_id)?, text).map_err(|e| e.to_string())
}
