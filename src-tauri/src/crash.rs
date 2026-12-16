//! "Why did my game crash?" – reads the crash report / log after a crash and turns it into
//! a plain sentence plus the mod(s) that are most likely to blame.
//!
//! Sources, newest first:
//! - `minecraft\crash-reports\crash-*.txt` (written by Minecraft itself when it crashes in-game)
//! - `minecraft\logs\latest.log` (always written; contains loader errors that happen before
//!   Minecraft could write a crash report, e.g. Fabric's "Incompatible mods found!")
//!
//! The analysis itself (`analyze`) is a pure function on text, so it can be unit tested.

use crate::instances::{self, Loader};
use crate::modmeta;
use serde::Serialize;
use std::path::Path;
use std::time::UNIX_EPOCH;
use tauri::AppHandle;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Culprit {
    pub file_name: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CrashExplanation {
    /// One sentence: what went wrong.
    pub summary: String,
    /// Extra lines: what to do, or the loader's own list of problems.
    pub hints: Vec<String>,
    /// Mods that are probably to blame (with a "switch off" button in the UI).
    pub culprits: Vec<Culprit>,
    /// Path of the crash report we read, for "open file".
    pub report_file: Option<String>,
    /// Out of memory: the RAM (MB) a "give it more RAM" button would set. None = no button
    /// (not a memory crash, or the PC has no RAM to spare).
    pub memory_fix_mb: Option<u32>,
    /// Set by `analyze` when Java ran out of memory; `explain_crash` turns it into memory_fix_mb.
    #[serde(skip)]
    pub out_of_memory: bool,
}

/// What we know about one installed mod jar, for mapping ids/packages/file names to a mod.
pub struct ModInfo {
    pub file_name: String,
    pub name: String,
    pub ids: Vec<String>,
    pub packages: Vec<String>,
}

/// Java version from a class file version ("class file version 65.0" → Java 21).
fn java_of_class_version(v: &str) -> Option<u32> {
    let major: u32 = v.split('.').next()?.trim().parse().ok()?;
    (major > 44).then(|| major - 44)
}

/// First capture after `marker` up to one of the `end` characters.
fn after<'a>(line: &'a str, marker: &str, end: &[char]) -> Option<&'a str> {
    let start = line.find(marker)? + marker.len();
    let rest = &line[start..];
    let stop = rest.find(|c| end.contains(&c)).unwrap_or(rest.len());
    let s = rest[..stop].trim();
    (!s.is_empty()).then_some(s)
}

/// Packages that belong to Minecraft, Java or the loaders – never a mod's fault on their own.
fn is_platform_package(class: &str) -> bool {
    const PLATFORM: [&str; 16] = [
        "java.", "javax.", "jdk.", "sun.", "com.sun.", "net.minecraft.", "com.mojang.", "net.fabricmc.loader.",
        "org.quiltmc.loader.", "net.minecraftforge.", "net.neoforged.", "cpw.mods.", "org.spongepowered.",
        "org.lwjgl.", "io.netty.", "com.google.",
    ];
    PLATFORM.iter().any(|p| class.starts_with(p))
}

/// Which mod a Java class belongs to: the mod with the longest matching package.
/// On a tie, the mod whose id appears in the class path wins (".../sodium/..." → Sodium).
fn owner_of_class(mods: &[ModInfo], class: &str) -> Option<usize> {
    if is_platform_package(class) {
        return None;
    }
    let path = class.replace('.', "/");
    mods.iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let len = m.packages.iter().filter(|p| path.starts_with(&format!("{p}/"))).map(|p| p.len()).max()?;
            let named = m.ids.iter().any(|id| path.split('/').any(|seg| seg.eq_ignore_ascii_case(id)));
            Some((i, len, named))
        })
        .max_by_key(|&(_, len, named)| (len, named))
        .map(|(i, _, _)| i)
}

fn push_unique(list: &mut Vec<usize>, i: usize) {
    if !list.contains(&i) {
        list.push(i);
    }
}

pub fn analyze(text: &str, mods: &[ModInfo]) -> CrashExplanation {
    let mut out = CrashExplanation::default();
    let mut culprit_files: Vec<usize> = Vec::new();
    let by_id = |id: &str| mods.iter().position(|m| m.ids.iter().any(|x| x.eq_ignore_ascii_case(id)));
    let by_file = |f: &str| {
        let f = f.rsplit(['/', '\\']).next().unwrap_or(f);
        mods.iter().position(|m| m.file_name.eq_ignore_ascii_case(f) || format!("{}.disabled", m.file_name).eq_ignore_ascii_case(f))
    };
    let by_class = |class: &str| owner_of_class(mods, class);

    let lines: Vec<&str> = text.lines().collect();
    let has = |s: &str| text.contains(s);

    // ── Most specific causes first ──
    if has("OutOfMemoryError: Metaspace") || has("OutOfMemoryError: Compressed class space") {
        // Not the RAM setting: the room for Java classes is full, which only happens when the
        // Java arguments cap it. More RAM wouldn't help, so no RAM button here.
        out.summary = tr!("Java hatte keinen Platz mehr für die Mods (Metaspace).", "Java ran out of room for the mods (Metaspace).");
        out.hints.push(tr!("Nimm -XX:MaxMetaspaceSize aus den Java-Argumenten der Instanz raus.", "Take -XX:MaxMetaspaceSize out of the instance's Java arguments."));
    } else if has("java.lang.OutOfMemoryError") || has("Java heap space") || has("GC overhead limit exceeded") {
        out.summary = tr!("Minecraft hatte zu wenig Arbeitsspeicher.", "Minecraft ran out of memory.");
        // explain_crash offers a "more RAM" button, or this hint when the PC has none to spare.
        out.out_of_memory = true;
    } else if has("Could not reserve enough space for object heap") || has("Invalid maximum heap size") || has("Could not create the Java Virtual Machine") {
        out.summary = tr!("Java hat den eingestellten RAM nicht bekommen.", "Java couldn't grab the RAM you set.");
        out.hints.push(tr!("Stell in den Einstellungen weniger RAM ein, oder schließ andere Programme.", "Set less RAM in the settings, or close other programs."));
    } else if let Some(line) = lines.iter().find(|l| l.contains("UnsupportedClassVersionError")) {
        let need = after(line, "class file version ", &[',', ' ', ')']).and_then(java_of_class_version);
        let have = after(line, "class file versions up to ", &[',', ' ', ')']).and_then(java_of_class_version);
        out.summary = match (need, have) {
            (Some(n), Some(h)) => tr!("Ein Mod braucht Java {n}, das Spiel läuft aber mit Java {h}.", "A mod needs Java {n}, but the game runs with Java {h}."),
            _ => tr!("Ein Mod braucht eine neuere Java-Version als das Spiel.", "A mod needs a newer Java version than the game."),
        };
        out.hints.push(tr!("Nimm eine ältere Version des Mods, die zu dieser Minecraft-Version passt.", "Use an older version of the mod that fits this Minecraft version."));
        // "foo/bar/Baz has been compiled by a more recent version…"
        if let Some(class) = line.split_whitespace().find(|w| w.contains('/') && !w.starts_with("java/")) {
            if let Some(i) = by_class(class) {
                push_unique(&mut culprit_files, i);
            }
        }
    } else if has("Incompatible mods found!") || has("incompatible mod set") || has("Incompatible mod set") || has("Mod resolution failed") {
        // Fabric/Quilt list the problems as " - Mod 'X' (x) 1.0 requires …" lines.
        out.summary = tr!("Deine Mods passen nicht zusammen, deshalb hat der Loader den Start abgebrochen.", "Your mods don't work together, so the loader stopped the start.");
        for l in &lines {
            let t = l.trim_start();
            if (t.starts_with("- ") || t.starts_with("\t- ")) && (t.contains("requires") || t.contains("incompatible") || t.contains("Replace") || t.contains("Install") || t.contains("Remove")) {
                if out.hints.len() < 8 && !out.hints.iter().any(|h| h == t) {
                    out.hints.push(t.trim_start_matches("- ").to_string());
                }
                // "Mod 'Iron Chests' (ironchests) 1.0 requires …"
                if let Some(id) = after(t, "(", &[')']) {
                    if let Some(i) = by_id(id) {
                        push_unique(&mut culprit_files, i);
                    }
                }
            }
        }
    } else if has("Missing or unsupported mandatory dependencies") || has("Unsupported installed optional dependencies") {
        // Forge/NeoForge: "Mod ID: 'jei', Requested by: 'recipeplus', Expected range: '[15,)', Actual version: '[MISSING]'"
        // The "optional" variant: the mod would work without it, but the installed copy is too old.
        out.summary = tr!("Deine Mods passen nicht zusammen, deshalb hat der Loader den Start abgebrochen.", "Your mods don't work together, so the loader stopped the start.");
        for l in lines.iter().filter(|l| l.contains("Requested by:")) {
            let (Some(need), Some(by)) = (after(l, "Mod ID: '", &['\'']), after(l, "Requested by: '", &['\''])) else { continue };
            let range = after(l, "Expected range: '", &['\'']).unwrap_or("");
            let have = after(l, "Actual version: '", &['\'']).unwrap_or("");
            let by_name = by_id(by).map(|i| mods[i].name.as_str()).unwrap_or(by);
            let hint = if have == "[MISSING]" {
                tr!("{by_name} braucht {need} {range}, das fehlt.", "{by_name} needs {need} {range}, which is missing.")
            } else {
                tr!("{by_name} braucht {need} {range}, da ist aber {have}.", "{by_name} needs {need} {range}, but {have} is there.")
            };
            if out.hints.len() < 8 && !out.hints.contains(&hint) {
                out.hints.push(hint);
            }
            if let Some(i) = by_id(by) {
                push_unique(&mut culprit_files, i);
            }
        }
    } else if let Some(line) = lines.iter().find(|l| l.contains("Missing language ")) {
        // NeoForge/Forge: "Missing language kotlinforforge version [5.10,) wanted by Cobblemon-….jar"
        // = a mod written in another language (Kotlin) and its language loader isn't installed.
        let lang = after(line, "Missing language ", &[' ']).unwrap_or("?");
        let missing = crate::compat::missing_name(lang);
        let culprit = after(line, "wanted by ", &['\n']).and_then(by_file);
        out.summary = match culprit {
            Some(i) => tr!("{} braucht {missing}, das fehlt.", "{} needs {missing}, which is missing.", mods[i].name),
            None => tr!("Ein Mod braucht {missing}, das fehlt.", "A mod needs {missing}, which is missing."),
        };
        out.hints.push(tr!("Installier {missing} über „Mods hinzufügen“.", "Install {missing} with \"Add mods\"."));
        if let Some(i) = culprit {
            push_unique(&mut culprit_files, i);
        }
    } else if let Some(line) = lines.iter().find(|l| l.contains(" constructed 0 mods")) {
        // Forge/NeoForge: "File C:\…\mods\foo.jar constructed 0 mods: [], but had 1 mods specified: [foo]"
        // = the jar describes a mod but its code isn't in there (half download, broken file, wrong loader build).
        let culprit = after(line, "File ", &['\n']).and_then(|f| f.split(" constructed").next()).and_then(by_file);
        out.summary = match culprit {
            Some(i) => tr!("Die Datei von {} ist kaputt oder unvollständig.", "The file of {} is broken or incomplete.", mods[i].name),
            None => tr!("Eine Mod-Datei ist kaputt oder unvollständig.", "A mod file is broken or incomplete."),
        };
        out.hints.push(tr!("Willst du den Mod behalten: lösch die Datei und installier ihn neu.", "Want to keep the mod: delete the file and install it again."));
        if let Some(i) = culprit {
            push_unique(&mut culprit_files, i);
        }
    } else if let Some(n) = lines.iter().position(|l| l.contains("error(s) during startup")) {
        // A mod's own startup check, e.g. REI: "Found 1 error(s) during startup:" then
        // "- Cloth Config 13.0.121 is an unsupported version of Roughly Enough Items …! Please use …".
        out.summary = tr!("Ein Mod hat beim Start ein Problem gefunden und das Spiel angehalten.", "A mod found a problem while starting and stopped the game.");
        for l in lines.iter().skip(n + 1).take(8) {
            let t = l.split("]: ").last().unwrap_or(l).trim();
            let Some(problem) = t.strip_prefix("- ") else { continue };
            if out.hints.len() < 6 {
                out.hints.push(problem.to_string());
            }
            // "X is an unsupported version of Y": Y is the mod that complains.
            if let Some(name) = after(problem, " version of ", &['!']) {
                let name = name.rsplit_once(' ').map(|(n, v)| if v.chars().next().is_some_and(|c| c.is_ascii_digit()) { n } else { name }).unwrap_or(name);
                if let Some(i) = mods.iter().position(|m| m.name.eq_ignore_ascii_case(name)) {
                    push_unique(&mut culprit_files, i);
                }
            }
        }
    } else if has("GLFW error 65542") || has("WGL: The driver does not appear to support OpenGL") || has("Pixel format not accelerated") {
        out.summary = tr!("Dein Grafiktreiber unterstützt OpenGL nicht richtig.", "Your graphics driver doesn't support OpenGL properly.");
        out.hints.push(tr!("Installier den neuesten Treiber für deine Grafikkarte (AMD, NVIDIA oder Intel).", "Install the newest driver for your graphics card (AMD, NVIDIA or Intel)."));
    } else if lines.iter().any(|l| {
        // Only a *missing* Fabric API class counts. (Before, any stack trace line that merely
        // passed through Fabric API matched, so lots of crashes were blamed on "Fabric API missing".)
        (l.contains("NoClassDefFoundError") || l.contains("ClassNotFoundException"))
            && (l.contains("net/fabricmc/fabric/api") || l.contains("net.fabricmc.fabric.api"))
    }) {
        out.summary = tr!("Fabric API fehlt oder ist ausgeschaltet.", "Fabric API is missing or switched off.");
        out.hints.push(tr!("Installier Fabric API über „Mods hinzufügen“ oder schalt sie wieder ein.", "Install Fabric API with \"Add mods\" or switch it back on."));
    }

    // ── Who is to blame? ──
    for (n, l) in lines.iter().enumerate() {
        // Mixin errors name the mod: "Mixin [foo.mixins.json:BarMixin] from mod foo failed".
        // Only real errors count: mixin WARN lines ("overwrite conflict", "visibility") are harmless.
        let is_error = !l.contains("/WARN]") && !l.contains("/INFO]")
            && (l.contains("ERROR") || l.contains("FATAL") || l.contains("failed") || l.contains("Exception") || l.contains("Critical"));
        if l.contains("Mixin") && is_error {
            if let Some(id) = after(l, "from mod ", &[' ', ']', ')', ',', ':']) {
                if let Some(i) = by_id(id) {
                    push_unique(&mut culprit_files, i);
                    if out.summary.is_empty() {
                        out.summary = tr!("{} verändert Minecraft auf eine Art, die nicht klappt (Mixin-Fehler).", "{} changes Minecraft in a way that doesn't work (mixin error).", mods[i].name);
                    }
                }
            }
        }
        // Crash reports since 1.17: "Suspected Mod(s):" followed by "\tName (id), Version: x"
        if l.trim_start().starts_with("Suspected Mod") {
            for s in lines.iter().skip(n + 1).take(5) {
                let t = s.trim();
                if t.is_empty() || t.starts_with("Stacktrace") {
                    break;
                }
                if let Some(i) = after(t, "(", &[')']).and_then(by_id) {
                    push_unique(&mut culprit_files, i);
                }
            }
        }
        // Forge/NeoForge: "Mod File: /path/to/foo.jar" and "Mod ID: 'foo'"
        if let Some(f) = after(l, "Mod File:", &['\n']) {
            if let Some(i) = by_file(f) {
                push_unique(&mut culprit_files, i);
            }
        }
        if let Some(id) = after(l, "Mod ID: '", &['\'']) {
            if let Some(i) = by_id(id) {
                push_unique(&mut culprit_files, i);
            }
        }
        // Forge's loading screen errors: "Failure message: …"
        if let Some(msg) = after(l, "Failure message:", &['\n']) {
            if out.hints.len() < 8 && !out.hints.iter().any(|h| h == msg) {
                out.hints.push(msg.to_string());
            }
        }
    }

    // Still nobody? The first stack trace line that belongs to a mod is a good guess.
    if culprit_files.is_empty() {
        for l in &lines {
            let t = l.trim_start();
            let Some(frame) = t.strip_prefix("at ") else { continue };
            // "at knot//me.jellysquid.mods.sodium.Foo.bar(Foo.java:12)" → class part
            let frame = frame.rsplit("//").next().unwrap_or(frame);
            let class = frame.split('(').next().unwrap_or(frame);
            if let Some(i) = by_class(class) {
                push_unique(&mut culprit_files, i);
                break;
            }
        }
    }

    // Fallback summary: Minecraft's own description and the exception.
    if out.summary.is_empty() {
        let description = lines.iter().find_map(|l| l.strip_prefix("Description: ")).map(str::trim);
        let exception = lines
            .iter()
            .map(|l| l.trim())
            .find(|l| (l.contains("Exception") || l.contains("Error")) && !l.starts_with("at ") && !l.starts_with("//") && l.contains(':')
                // Not warnings: mods that look for optional classes log "Error loading class" all the time.
                && !l.contains("/WARN]") && !l.contains("/INFO]"))
            .map(|l| l.chars().take(200).collect::<String>());
        out.summary = match culprit_files.first() {
            Some(&i) => tr!("Das Spiel ist abgestürzt, wahrscheinlich wegen {}.", "The game crashed, probably because of {}.", mods[i].name),
            None => tr!("Das Spiel ist abgestürzt, aber warum ist nicht eindeutig.", "The game crashed, but it's not clear why."),
        };
        if let Some(d) = description {
            out.hints.push(tr!("Minecraft sagt: {d}", "Minecraft says: {d}"));
        }
        if let Some(e) = exception {
            out.hints.push(tr!("Fehler: {e}", "Error: {e}"));
        }
    }
    // ("Turn the mod off to test it" lives in the dialog's culprit box now, so it disappears
    // when Kubiq can repair the problem itself.)
    out.culprits = culprit_files
        .into_iter()
        .take(3)
        .map(|i| Culprit { file_name: mods[i].file_name.clone(), name: mods[i].name.clone() })
        .collect();
    out
}

/// Java itself died in native code (graphics driver, …): it writes `hs_err_pid<n>.log` into the
/// game folder. We only take two things from it: the "problematic frame" (which DLL) and the
/// Java stack (which mod called it). The file also contains the full command line incl. the
/// login token, so it is never shown or copied anywhere.
pub fn analyze_native(hs_err: &str, mods: &[ModInfo]) -> Option<CrashExplanation> {
    let lines: Vec<&str> = hs_err.lines().collect();
    let frame_at = lines.iter().position(|l| l.contains("Problematic frame:"))?;
    let frame = lines.get(frame_at + 1)?.trim_start_matches('#').trim();
    // "C  [lwjgl_opengl.dll+0xc857]" → "lwjgl_opengl.dll"
    let dll = after(frame, "[", &['+', ']']).unwrap_or(frame).to_string();
    let lower = dll.to_lowercase();
    let graphics = ["opengl", "atio6", "atig6", "nvoglv", "ig9icd", "ig11icd", "ig12icd", "amdxc", "vulkan", "glfw"].iter().any(|g| lower.contains(g));

    let mut out = CrashExplanation::default();
    let mut culprits = Vec::new();
    let mut in_java = false;
    for l in &lines {
        if l.starts_with("Java frames:") {
            in_java = true;
            continue;
        }
        if in_java {
            if l.trim().is_empty() {
                break;
            }
            // "j  net.caffeinemc.mods.sodium.client.Foo.bar()V+3" → class part before the method
            let Some(sig) = l.get(3..) else { continue };
            let class = sig.split('(').next().unwrap_or(sig);
            let class = class.rsplit_once('.').map(|(c, _)| c).unwrap_or(class);
            if let Some(i) = owner_of_class(mods, class) {
                push_unique(&mut culprits, i);
            }
        }
    }
    if graphics {
        out.summary = tr!("Das Spiel ist im Grafiktreiber abgestürzt (OpenGL).", "The game crashed in the graphics driver (OpenGL).");
        out.hints.push(tr!("Hast du zwei Mods drin, die beide die Grafik ersetzen (z. B. Sodium und Radiance, oder OptiFine)? Behalt nur einen.", "Got two mods that both replace the graphics (like Sodium and Radiance, or OptiFine)? Keep just one."));
        out.hints.push(tr!("Installier den neuesten Treiber für deine Grafikkarte.", "Install the newest driver for your graphics card."));
        out.hints.push(tr!("Programme mit Overlay können das auslösen: MSI Afterburner/RivaTuner, Discord, Medal, OBS. Schließ sie testweise.", "Programs with an overlay can cause this: MSI Afterburner/RivaTuner, Discord, Medal, OBS. Close them to test."));
    } else {
        out.summary = tr!("Java ist abgestürzt (in {dll}).", "Java crashed (in {dll}).");
        out.hints.push(tr!("Das passiert meist durch Treiber, Overlays oder einen Mod mit eigenem nativen Code.", "This is usually caused by drivers, overlays or a mod with its own native code."));
    }
    out.culprits = culprits
        .into_iter()
        .take(3)
        .map(|i| Culprit { file_name: mods[i].file_name.clone(), name: mods[i].name.clone() })
        .collect();
    Some(out)
}

/// RAM for the "give it more RAM" button: 2 GB more, but never past three quarters of the
/// PC's memory (Windows and the browser need the rest) and never past 16 GB (more only makes
/// the garbage collector slower). None if that isn't more than now.
fn more_memory(current_mb: u32, pc_mb: u64) -> Option<u32> {
    let cap = ((pc_mb * 3 / 4).min(16384) as u32) / 512 * 512;
    let target = (current_mb + 2048).min(cap);
    (target > current_mb).then_some(target)
}

/// Newest file in `dir` whose name matches, written after `since` (seconds).
fn newest_file(dir: &Path, since: u64, matches: impl Fn(&str) -> bool) -> Option<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| matches(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let modified = e.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
            (modified + 5 >= since).then_some((modified, e.path()))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

/// Newest crash report that was written after `since` (seconds), if any.
fn newest_crash_report(game_dir: &Path, since: u64) -> Option<std::path::PathBuf> {
    newest_file(&game_dir.join("crash-reports"), since, |n| n.ends_with(".txt"))
}

fn installed_mods(mods_dir: &Path) -> Vec<ModInfo> {
    let titles: std::collections::HashMap<String, String> =
        crate::mods::list(mods_dir).into_iter().map(|m| (m.entry.file_name.clone(), m.entry.title.clone())).collect();
    let mut out = Vec::new();
    for entry in std::fs::read_dir(mods_dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Only switched-on mods can have crashed the game.
        if !name.ends_with(".jar") {
            continue;
        }
        let Ok(file) = std::fs::File::open(entry.path()) else { continue };
        let meta = modmeta::read_jar(std::io::BufReader::new(file));
        let ids: Vec<String> = meta.own.iter().map(|m| m.id.clone()).collect();
        // A Modrinth title wins; for hand-added jars mods.json only has the file name as title,
        // so the mod's own name ("Old Mod" instead of "old-mod") is nicer.
        let display = titles
            .get(&name)
            .filter(|t| t.as_str() != name.trim_end_matches(".jar"))
            .cloned()
            .or_else(|| meta.own.first().map(|m| m.name.clone()))
            .unwrap_or_else(|| name.trim_end_matches(".jar").to_string());
        out.push(ModInfo { file_name: name, name: display, ids, packages: meta.packages });
    }
    out
}

/// Tauri command: explains the last crash of an instance.
#[tauri::command]
pub async fn explain_crash(app: AppHandle, instance_id: String) -> Result<CrashExplanation, String> {
    let instance = instances::load(&app, &instance_id)?;
    let game_dir = crate::paths::instances_dir(&app)?.join(&instance.id).join("minecraft");
    let since = instance.last_played.unwrap_or(0);
    let current_mb = instance.memory_mb.unwrap_or_else(|| crate::settings::load(&app).memory_mb);
    tokio::task::spawn_blocking(move || {
        let mods = if instance.loader == Loader::Vanilla { Vec::new() } else { installed_mods(&game_dir.join("mods")) };
        // A native crash (hs_err_pid*.log) means Minecraft never got to write its own report.
        let native = newest_file(&game_dir, since, |n| n.starts_with("hs_err_pid") && n.ends_with(".log"));
        if let Some(text) = native.and_then(|p| std::fs::read_to_string(p).ok()) {
            if let Some(out) = analyze_native(&text, &mods) {
                return out;
            }
        }
        let report = newest_crash_report(&game_dir, since);
        let mut text = report.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        // The log has the loader errors; keep only the end (logs of long sessions get big).
        if let Ok(log) = std::fs::read_to_string(game_dir.join("logs").join("latest.log")) {
            let tail: Vec<&str> = log.lines().rev().take(1500).collect();
            text.push('\n');
            text.push_str(&tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
        }
        // Some packs (Crash Assistant in Better MC) send the game's error output to its own file,
        // so messages like REI's startup errors never reach latest.log. Only if written this start.
        let stderr_file = game_dir.join("logs").join("stderr_stream.log");
        let fresh = std::fs::metadata(&stderr_file).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).is_some_and(|t| t.as_secs() + 5 >= since);
        if fresh {
            if let Ok(err) = std::fs::read_to_string(&stderr_file) {
                let tail: Vec<&str> = err.lines().rev().take(300).collect();
                text.push('\n');
                text.push_str(&tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
            }
        }
        if text.trim().is_empty() {
            return CrashExplanation {
                summary: tr!("Das Spiel ist abgestürzt, hat aber keinen Crash-Report hinterlassen.", "The game crashed without leaving a crash report."),
                hints: vec![tr!("Schau ins Log, in den letzten Zeilen steht meistens, was schiefging.", "Check the log, the last few lines usually show what went wrong.")],
                ..Default::default()
            };
        }
        let mut out = analyze(&text, &mods);
        out.report_file = report.map(|p| p.to_string_lossy().into_owned());
        if out.out_of_memory {
            out.memory_fix_mb = more_memory(current_mb, crate::tuning::hardware().ram_mb);
            if out.memory_fix_mb.is_none() {
                out.hints.push(tr!(
                    "Mehr RAM geht auf diesem PC nicht. Schließ andere Programme oder nimm ein paar große Mods raus.",
                    "This PC has no more RAM to give. Close other programs or take out a few big mods."
                ));
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods() -> Vec<ModInfo> {
        vec![
            ModInfo { file_name: "lithium.jar".into(), name: "Lithium".into(), ids: vec!["lithium".into()], packages: vec!["net/caffeinemc/mods/lithium".into(), "net/caffeinemc/mods".into()] },
            ModInfo { file_name: "sodium.jar".into(), name: "Sodium".into(), ids: vec!["sodium".into()], packages: vec!["net/caffeinemc/mods/sodium".into(), "net/caffeinemc/mods".into()] },
            ModInfo { file_name: "ironchests.jar".into(), name: "Iron Chests".into(), ids: vec!["ironchests".into()], packages: vec!["com/progwml6/ironchest".into()] },
        ]
    }

    #[test]
    fn out_of_memory() {
        crate::i18n::set_language("de".into());
        let e = analyze("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space", &mods());
        assert!(e.summary.contains("Arbeitsspeicher"));
        // Metaspace is capped by Java arguments, not the RAM setting: no RAM button.
        let e = analyze("Caused by: java.lang.OutOfMemoryError: Metaspace", &mods());
        assert!(e.summary.contains("Metaspace") && !e.out_of_memory, "{}", e.summary);
    }

    #[test]
    fn fabric_api_in_stack_trace_is_not_missing() {
        crate::i18n::set_language("de".into());
        // A normal crash whose stack passes through Fabric API must not say "Fabric API fehlt".
        let e = analyze("java.lang.NullPointerException: x\n\tat net.fabricmc.fabric.api.event.Event.invoker(Event.java:1)", &mods());
        assert!(!e.summary.contains("Fabric API"), "{}", e.summary);
        let e = analyze("java.lang.NoClassDefFoundError: net/fabricmc/fabric/api/event/Event", &mods());
        assert!(e.summary.contains("Fabric API"), "{}", e.summary);
    }

    #[test]
    fn memory_button() {
        assert!(analyze("java.lang.OutOfMemoryError: Java heap space", &mods()).out_of_memory);
        assert_eq!(more_memory(4096, 16384), Some(6144));
        assert_eq!(more_memory(4096, 8192), Some(6144)); // 3/4 of 8 GB = 6 GB
        assert_eq!(more_memory(6144, 8192), None); // nothing left to give
        assert_eq!(more_memory(15360, 65536), Some(16384));
    }

    #[test]
    fn java_version() {
        let e = analyze(
            "java.lang.UnsupportedClassVersionError: net/caffeinemc/mods/sodium/Foo has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0",
            &mods(),
        );
        assert!(e.summary.contains("Java 21"), "{}", e.summary);
        assert!(e.summary.contains("Java 17"));
        assert_eq!(e.culprits[0].name, "Sodium");
    }

    #[test]
    fn forge_missing_dependency() {
        crate::i18n::set_language("de".into());
        // Real Forge 47.3.0 log lines (tested with a mod that needs JEI).
        let text = "[19:14:26] [main/ERROR]: Missing or unsupported mandatory dependencies:\n\tMod ID: 'jei', Requested by: 'ironchests', Expected range: '[15,)', Actual version: '[MISSING]'\n";
        let e = analyze(text, &mods());
        assert!(e.summary.contains("passen nicht zusammen"), "{}", e.summary);
        assert!(e.hints.iter().any(|h| h.contains("Iron Chests braucht jei [15,)")), "{:?}", e.hints);
        assert_eq!(e.culprits[0].file_name, "ironchests.jar");

        // A jar without the mod's code (real Forge lines, tested with a broken jar).
        let text = "[Render thread/FATAL]: File C:\\Users\\x\\mods\\ironchests.jar constructed 0 mods: [], but had 1 mods specified: [ironchests]\n[Render thread/FATAL]: Failed to initialize mod containers\n";
        let e = analyze(text, &mods());
        assert!(e.summary.contains("Iron Chests") && e.summary.contains("kaputt"), "{}", e.summary);
        assert_eq!(e.culprits[0].file_name, "ironchests.jar");
        // An optional mod that is there but too old (real Forge 47.4 lines, Better MC 4 without Curios).
        let text = "[main/ERROR]: Unsupported installed optional dependencies:\n\tMod ID: 'curios', Requested by: 'ironchests', Expected range: '[5.14.1,)', Actual version: '5.6.1+1.20.1'\n[main/ERROR]: Skipping early mod setup due to previous error\n";
        let e = analyze(text, &mods());
        assert!(e.summary.contains("passen nicht zusammen"), "{}", e.summary);
        assert!(e.hints[0].contains("5.6.1"), "{:?}", e.hints);
        // A Kotlin mod without its language loader (real NeoForge 21.1 lines, Cobblemon pack).
        let text = "[main/WARN]: Error loading class: a/b/C (java.lang.ClassNotFoundException: a.b.C)\n[main/ERROR]: Missing language kotlinforforge version [5.10,) wanted by ironchests.jar\n[main/ERROR]: Skipping early mod setup due to previous error\n";
        let e = analyze(text, &mods());
        assert!(e.summary.contains("Iron Chests") && e.summary.contains("Kotlin for Forge"), "{}", e.summary);
        // The harmless WARN line must not be shown as "the error".
        let e = analyze("[main/WARN]: Error loading class: a/b/C (java.lang.ClassNotFoundException: a.b.C)\n", &mods());
        assert!(!e.hints.iter().any(|h| h.contains("Error loading class")), "{:?}", e.hints);
    }

    #[test]
    fn fabric_incompatible() {
        crate::i18n::set_language("de".into());
        let text = "net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\nA potential solution has been determined:\n\t - Install fabric-api, version 0.90 or later.\nUnmet dependency listing:\n\t - Mod 'Iron Chests' (ironchests) 1.0 requires version 0.90 or later of fabric-api, which is missing!\n";
        let e = analyze(text, &mods());
        assert!(e.summary.contains("passen nicht zusammen"));
        assert_eq!(e.culprits[0].file_name, "ironchests.jar");
        assert!(e.hints.iter().any(|h| h.contains("requires")));
    }

    #[test]
    fn native_graphics_crash() {
        crate::i18n::set_language("de".into());
        let text = "#\n# Problematic frame:\n# C  [lwjgl_opengl.dll+0xc857]\n#\nJava frames: (J=compiled)\nj  org.lwjgl.opengl.GL11C.glGetString(I)Ljava/lang/String;+1\nj  net.caffeinemc.mods.sodium.client.GlContextInfo.create()V+3\nj  net.minecraft.client.main.Main.main()V+1\n\n";
        let e = analyze_native(text, &mods()).unwrap();
        assert!(e.summary.contains("Grafiktreiber"));
        assert_eq!(e.culprits[0].name, "Sodium");
        // A harmless mixin warning must not blame anyone.
        let e = analyze("[main/WARN]: Method overwrite conflict for method_1 in modernfix.mixins.json:Foo from mod sodium, previously written by x", &mods());
        assert!(e.culprits.is_empty());
    }

    #[test]
    fn mixin_and_stack_trace() {
        let e = analyze("Mixin [sodium.mixins.json:FooMixin] from mod sodium failed injection check", &mods());
        assert_eq!(e.culprits[0].name, "Sodium");
        let e = analyze(
            "Description: Ticking block entity\njava.lang.NullPointerException: x\n\tat net.minecraft.world.Foo.tick(Foo.java:1)\n\tat knot//com.progwml6.ironchest.common.Chest.tick(Chest.java:5)",
            &mods(),
        );
        assert!(e.summary.contains("Iron Chests"), "{}", e.summary);
        assert!(e.hints.iter().any(|h| h.contains("Ticking block entity")));
    }
}

// ───────────────────────── "Hilfe holen" ─────────────────────────

/// Removes things that identify the player before the report is shared: the Windows user
/// folder (contains the account name), the Minecraft name and UUID, and any token-looking
/// launch argument. Pure function, unit tested.
pub fn scrub(text: &str, secrets: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let lower = line.to_lowercase();
        // Launch arguments / session lines can carry the login token: drop the whole line.
        if lower.contains("accesstoken") || lower.contains("access_token") || lower.contains("session id is") || lower.contains("--xuid") {
            out.push_str("[removed]\n");
            continue;
        }
        let mut l = line.to_string();
        for s in secrets.iter().filter(|s| s.len() >= 3) {
            l = l.replace(s.as_str(), "<hidden>");
        }
        out.push_str(&l);
        out.push('\n');
    }
    out
}

/// Tauri command: a ready-to-paste text about the last crash (for Discord or a forum):
/// versions, Kubiq's explanation, the mod list and the first lines of the error. Personal
/// things are removed (`scrub`). Discord turns long pastes into a file by itself.
#[tauri::command]
pub async fn crash_help_report(app: AppHandle, instance_id: String) -> Result<String, String> {
    let explanation = explain_crash(app.clone(), instance_id.clone()).await?;
    let instance = instances::load(&app, &instance_id)?;
    let game_dir = crate::paths::instances_dir(&app)?.join(&instance.id).join("minecraft");
    let since = instance.last_played.unwrap_or(0);

    // Who must not appear in the text.
    let mut secrets = Vec::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        secrets.push(home.clone());
        secrets.push(home.replace('\\', "/"));
        if let Some(user) = Path::new(&home).file_name() {
            secrets.push(format!("\\{}\\", user.to_string_lossy()));
            secrets.push(format!("/{}/", user.to_string_lossy()));
        }
    }
    if let Some(acc) = crate::auth::load_account(&app) {
        secrets.push(acc.name);
        secrets.push(acc.uuid);
    }

    let mods_dir = game_dir.join("mods");
    let mods = crate::mods::list(&mods_dir);
    let kubiq = app.package_info().version.to_string();

    let mut t = String::new();
    t.push_str(&tr!("**Minecraft-Absturz** (Bericht von Kubiq {})\n", "**Minecraft crash** (report from Kubiq {})\n", kubiq));
    t.push_str(&format!(
        "Minecraft {} · {}{} · {} {}\n\n",
        instance.game_version,
        instance.loader.label(),
        instance.loader_version.as_deref().map(|v| format!(" {v}")).unwrap_or_default(),
        mods.iter().filter(|m| m.enabled).count(),
        tr!("Mods an", "mods on"),
    ));
    t.push_str(&tr!("**Kubiq sagt:** {}\n", "**Kubiq says:** {}\n", explanation.summary));
    for h in &explanation.hints {
        t.push_str(&format!("- {h}\n"));
    }
    if !explanation.culprits.is_empty() {
        let names: Vec<&str> = explanation.culprits.iter().map(|c| c.name.as_str()).collect();
        t.push_str(&tr!("Wahrscheinlich schuld: {}\n", "Probably to blame: {}\n", names.join(", ")));
    }
    if instance.loader != Loader::Vanilla {
        t.push_str(&tr!("\n**Mods**\n", "\n**Mods**\n"));
        let mut list: Vec<String> = mods
            .iter()
            .map(|m| {
                let v = m.entry.version_number.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
                let off = if m.enabled { "" } else { " (off)" };
                format!("{}{v}{off}", m.entry.title)
            })
            .collect();
        list.sort_by_key(|s| s.to_lowercase());
        t.push_str(&list.join(", "));
        t.push('\n');
    }

    // The error itself: the start of the crash report, otherwise the end of the log.
    let excerpt: Vec<String> = if let Some(text) = newest_crash_report(&game_dir, since).and_then(|p| std::fs::read_to_string(p).ok()) {
        text.lines().take(60).map(|l| l.chars().take(300).collect()).collect()
    } else if let Ok(log) = std::fs::read_to_string(game_dir.join("logs").join("latest.log")) {
        let lines: Vec<&str> = log.lines().collect();
        lines[lines.len().saturating_sub(60)..].iter().map(|l| l.chars().take(300).collect()).collect()
    } else {
        Vec::new()
    };
    if !excerpt.is_empty() {
        t.push_str(&tr!("\n**Fehler**\n```\n", "\n**Error**\n```\n"));
        t.push_str(&excerpt.join("\n"));
        t.push_str("\n```\n");
    }
    Ok(scrub(&t, &secrets))
}

#[cfg(test)]
mod help_tests {
    use super::scrub;

    #[test]
    fn hides_personal_things() {
        let text = "at C:\\Users\\Max\\AppData\\x.jar\nSetting user: Steve123\n--accessToken eyJhbGci\nfine line";
        let out = scrub(text, &["C:\\Users\\Max".into(), "Steve123".into()]);
        assert!(!out.contains("Max"), "{out}");
        assert!(!out.contains("Steve123"));
        assert!(!out.contains("eyJhbGci"));
        assert!(out.contains("fine line"));
    }
}
