//! Understanding Mojang's per-version JSON and getting every file it lists.
//!
//! A version JSON (e.g. 1.21.4.json) says:
//! - which game jar to download (`downloads.client`)
//! - which libraries it needs (`libraries`, some only on certain operating systems)
//! - which sounds/textures/languages it needs (`assetIndex`)
//! - which Java version it wants (`javaVersion`)
//! - how to build the command line (`arguments` or, for old versions, `minecraftArguments`)

use crate::download::{self, Job};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

// ───────────────────────── JSON shapes ─────────────────────────

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub main_class: String,
    /// 1.13+ style arguments.
    pub arguments: Option<Arguments>,
    /// Pre-1.13 style: one string with ${placeholders}.
    pub minecraft_arguments: Option<String>,
    pub asset_index: AssetIndexRef,
    pub downloads: VersionDownloads,
    pub libraries: Vec<Library>,
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
    /// Name shown to the game as ${version_name} – the loader's profile id if a loader is used.
    #[serde(skip)]
    pub profile_id: Option<String>,
    /// Modern Forge/NeoForge bring their own patched copy of the game; the plain vanilla jar
    /// must then NOT be on the classpath (Java would see the game twice and refuse to start).
    #[serde(skip)]
    pub skip_client_jar: bool,
}

/// A mod loader's version JSON (Fabric, Quilt, Forge, NeoForge). It only lists what changes
/// compared to vanilla ("inheritsFrom"), so almost everything is optional.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PartialVersion {
    pub id: String,
    pub inherits_from: Option<String>,
    pub main_class: Option<String>,
    pub arguments: Option<Arguments>,
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    pub java_version: Option<JavaVersion>,
}

/// "group:artifact:...:classifier" without the version, so two versions of one library match.
fn library_key(name: &str) -> String {
    let name = name.split('@').next().unwrap_or(name);
    let parts: Vec<&str> = name.split(':').collect();
    match parts.as_slice() {
        [g, a, _v, c, ..] => format!("{g}:{a}:{c}"),
        [g, a, ..] => format!("{g}:{a}"),
        _ => name.to_string(),
    }
}

/// Puts a loader on top of vanilla: loader libraries win over vanilla ones with the same name,
/// the loader's main class is used, and its arguments are added (or, for old Forge, replace vanilla's).
pub fn merge(vanilla: &VersionJson, loader: PartialVersion) -> VersionJson {
    let mut merged = vanilla.clone();
    merged.profile_id = Some(loader.id.clone());
    if let Some(main) = loader.main_class {
        merged.main_class = main;
    }
    if let Some(java) = loader.java_version {
        merged.java_version = Some(java);
    }
    if let Some(args) = loader.minecraft_arguments {
        merged.minecraft_arguments = Some(args);
    }
    if let Some(extra) = loader.arguments {
        let base = merged.arguments.get_or_insert_with(Arguments::default);
        base.game.extend(extra.game);
        base.jvm.extend(extra.jvm);
    }
    let loader_keys: std::collections::HashSet<String> = loader.libraries.iter().map(|l| library_key(&l.name)).collect();
    let mut libraries = loader.libraries;
    libraries.extend(vanilla.libraries.iter().filter(|l| !loader_keys.contains(&library_key(&l.name))).cloned());
    merged.libraries = libraries;
    merged
}

#[derive(Deserialize, Clone, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

/// An argument is either a plain string or "these values, but only if the rules match".
#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Library {
    /// Maven coordinates, e.g. "org.lwjgl:lwjgl:3.3.3:natives-windows"
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
    /// Old versions: OS name → classifier with the native files, e.g. "windows" → "natives-windows".
    pub natives: Option<HashMap<String, String>>,
    /// Some libraries (Fabric, old Forge) only give a Maven repository URL.
    pub url: Option<String>,
    /// Fabric/Quilt put the checksum here instead of under `downloads`.
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// Old Forge (≤1.12): `false` means "server only".
    pub clientreq: Option<bool>,
}

#[derive(Deserialize, Clone)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Deserialize, Clone)]
pub struct Artifact {
    pub path: Option<String>,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Deserialize, Clone)]
pub struct VersionDownloads {
    pub client: Artifact,
    /// The dedicated server jar (very old versions don't have one).
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Deserialize, Clone)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Deserialize, Clone)]
pub struct LoggingClient {
    /// e.g. "-Dlog4j.configurationFile=${path}"
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Deserialize, Clone)]
pub struct LoggingFile {
    pub id: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
    /// Very old versions (≤1.6) want the files under their real names instead of by hash.
    #[serde(rename = "virtual", default)]
    is_virtual: bool,
    #[serde(default)]
    map_to_resources: bool,
}

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

// ───────────────────────── Rules (which OS gets what) ─────────────────────────

/// Mojang's name for this operating system.
pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn rule_matches(rule: &Rule) -> bool {
    if let Some(os) = &rule.os {
        if os.name.as_deref().is_some_and(|n| n != os_name()) {
            return false;
        }
        // "x86" in Mojang's rules means 32-bit.
        if os.arch.as_deref() == Some("x86") && cfg!(target_pointer_width = "64") {
            return false;
        }
    }
    // Features (demo mode, custom resolution, quick play...) are all off for us.
    if let Some(features) = &rule.features {
        if features.values().any(|&wanted| wanted) {
            return false;
        }
    }
    true
}

/// No rules = allowed. Otherwise the last matching rule decides.
pub fn rules_allow(rules: Option<&[Rule]>) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

// ───────────────────────── Libraries ─────────────────────────

/// "group:artifact:version[:classifier][@ext]" → "group/path/artifact/version/artifact-version[-classifier].ext"
pub fn maven_path(name: &str) -> Option<String> {
    let (name, ext) = match name.split_once('@') {
        Some((n, e)) => (n, e),
        None => (name, "jar"),
    };
    let mut parts = name.split(':');
    let group = parts.next()?;
    let artifact = parts.next()?;
    let version = parts.next()?;
    let classifier = parts.next();
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{}/{artifact}/{version}/{file}", group.replace('.', "/")))
}

/// Natives for other CPU types (e.g. "natives-windows-arm64" on an x64 PC) are skipped.
fn native_classifier_fits(classifier: &str) -> bool {
    let arch = std::env::consts::ARCH; // "x86_64", "aarch64", "x86"
    if classifier.ends_with("-arm64") || classifier.ends_with("-aarch_64") {
        return arch == "aarch64";
    }
    if classifier.ends_with("-x86") {
        return arch == "x86";
    }
    true
}

/// Everything a version needs on disk, worked out from its JSON.
pub struct ResolvedFiles {
    /// Jars that go on the Java classpath, in order (game jar last).
    pub classpath: Vec<PathBuf>,
    /// Jars whose .dll/.so files must be unpacked into the natives folder.
    pub native_jars: Vec<PathBuf>,
    /// Everything that has to be downloaded.
    pub jobs: Vec<Job>,
}

pub fn resolve_libraries(version: &VersionJson, meta: &Path) -> ResolvedFiles {
    let mut files = resolve_library_list(&version.libraries, meta);

    // The game itself.
    let client_jar = client_jar_path(meta, &version.id);
    let c = &version.downloads.client;
    files.jobs.push(Job { url: c.url.clone(), path: client_jar.clone(), sha1: c.sha1.clone(), size: c.size });
    if !version.skip_client_jar {
        files.classpath.push(client_jar);
    }
    files
}

pub fn client_jar_path(meta: &Path, version_id: &str) -> PathBuf {
    meta.join("versions").join(version_id).join(format!("{version_id}.jar"))
}

/// Old Forge versions still point at a Maven address that moved.
fn fix_repo_url(url: &str) -> String {
    let url = url.replace("http://files.minecraftforge.net/maven/", "https://maven.minecraftforge.net/");
    let url = url.replace("https://files.minecraftforge.net/maven/", "https://maven.minecraftforge.net/");
    if url.ends_with('/') { url } else { format!("{url}/") }
}

/// Works out paths and downloads for a list of libraries (also used for Forge's installer tools).
pub fn resolve_library_list(libraries: &[Library], meta: &Path) -> ResolvedFiles {
    let lib_dir = meta.join("libraries");
    let mut classpath = Vec::new();
    let mut native_jars = Vec::new();
    let mut jobs = Vec::new();
    // Some versions list the same library twice; keep the first.
    let mut seen = std::collections::HashSet::new();

    for lib in libraries {
        if !rules_allow(lib.rules.as_deref()) || lib.clientreq == Some(false) {
            continue;
        }

        // Old style natives: a separate "classifier" download, never on the classpath.
        if let Some(natives) = &lib.natives {
            if let Some(classifier) = natives.get(os_name()) {
                let bits = if cfg!(target_pointer_width = "64") { "64" } else { "32" };
                let classifier = classifier.replace("${arch}", bits);
                if let Some(art) = lib.downloads.as_ref().and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&classifier)) {
                    if let Some(path) = art.path.clone().or_else(|| maven_path(&format!("{}:{classifier}", lib.name))) {
                        let file = lib_dir.join(&path);
                        jobs.push(Job { url: art.url.clone(), path: file.clone(), sha1: art.sha1.clone(), size: art.size });
                        native_jars.push(file);
                    }
                }
            }
        }

        // The main jar of the library.
        let classifier = lib.name.split(':').nth(3);
        if classifier.is_some_and(|c| c.starts_with("natives-") && !native_classifier_fits(c)) {
            continue;
        }
        let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        let (url, path, sha1, size) = match artifact {
            Some(a) => match a.path.clone().or_else(|| maven_path(&lib.name)) {
                Some(p) => (a.url.clone(), p, a.sha1.clone(), a.size),
                None => continue,
            },
            None => {
                // Only a Maven name (+ maybe repository URL) given.
                if lib.natives.is_some() {
                    continue; // old-style native-only entry, handled above
                }
                let Some(p) = maven_path(&lib.name) else { continue };
                let base = fix_repo_url(lib.url.as_deref().unwrap_or("https://libraries.minecraft.net/"));
                (format!("{base}{p}"), p, lib.sha1.clone(), lib.size)
            }
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let file = lib_dir.join(&path);
        // An empty URL means "this file is created locally" (by Forge's installer) – nothing to download.
        if !url.is_empty() {
            jobs.push(Job { url, path: file.clone(), sha1, size });
        }
        if classifier.is_some_and(|c| c.starts_with("natives-")) {
            native_jars.push(file.clone());
        }
        classpath.push(file);
    }

    ResolvedFiles { classpath, native_jars, jobs }
}

/// Unpacks the native libraries (.dll on Windows) into one flat folder for Java's `java.library.path`.
pub fn extract_natives(jars: &[PathBuf], target: &Path) -> Result<(), String> {
    std::fs::create_dir_all(target).map_err(|e| e.to_string())?;
    let wrong_arch = ["/x86/", "/arm64/", "/aarch64/", "/arm32/"];
    for jar in jars {
        let file = std::fs::File::open(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", jar.display()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().replace('\\', "/");
            let is_native = [".dll", ".so", ".dylib", ".jnilib"].iter().any(|ext| name.ends_with(ext));
            if entry.is_dir() || name.starts_with("META-INF/") || !is_native {
                continue;
            }
            if cfg!(target_arch = "x86_64") && wrong_arch.iter().any(|w| format!("/{name}").contains(w)) {
                continue;
            }
            // Flatten: "windows/x64/org/lwjgl/lwjgl.dll" → "lwjgl.dll"
            let Some(file_name) = Path::new(&name).file_name() else { continue };
            let out = target.join(file_name);
            if out.exists() {
                continue;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            std::fs::write(&out, buf).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ───────────────────────── Version JSON + assets ─────────────────────────

pub async fn load_version_json(meta: &Path, id: &str, url: &str, sha1: &str) -> Result<VersionJson, String> {
    let path = meta.join("versions").join(id).join(format!("{id}.json"));
    let bytes = download::cached_bytes(url, &path, Some(sha1)).await?;
    serde_json::from_slice(&bytes).map_err(|e| tr!("Versionsdatei von {id} ist unlesbar: {e}", "Version file of {id} is unreadable: {e}"))
}

/// What `prepare_assets` found out.
pub struct Assets {
    pub jobs: Vec<Job>,
    /// Value for ${assets_root}
    pub root: PathBuf,
    /// Value for ${game_assets} (old versions)
    pub game_assets: PathBuf,
    /// Files that must be copied to their real names after download (old versions only).
    pub copies: Vec<(PathBuf, PathBuf)>,
}

pub async fn prepare_assets(version: &VersionJson, meta: &Path, game_dir: &Path) -> Result<Assets, String> {
    let root = meta.join("assets");
    let idx = &version.asset_index;
    let bytes = download::cached_bytes(&idx.url, &root.join("indexes").join(format!("{}.json", idx.id)), Some(&idx.sha1)).await?;
    let index: AssetIndex = serde_json::from_slice(&bytes).map_err(|e| format!("Asset-Index unlesbar: {e}"))?;

    let virtual_dir = root.join("virtual").join(&idx.id);
    let mut jobs = Vec::with_capacity(index.objects.len());
    let mut copies = Vec::new();
    for (name, obj) in &index.objects {
        let prefix = &obj.hash[..2];
        let path = root.join("objects").join(prefix).join(&obj.hash);
        jobs.push(Job {
            url: format!("https://resources.download.minecraft.net/{prefix}/{}", obj.hash),
            path: path.clone(),
            sha1: Some(obj.hash.clone()),
            size: Some(obj.size),
        });
        if index.map_to_resources {
            copies.push((path.clone(), game_dir.join("resources").join(name)));
        } else if index.is_virtual {
            copies.push((path, virtual_dir.join(name)));
        }
    }
    let game_assets = if index.map_to_resources { game_dir.join("resources") } else { virtual_dir };
    Ok(Assets { jobs, root, game_assets, copies })
}

/// Old versions only: put asset files under their real names.
pub fn apply_asset_copies(copies: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    for (from, to) in copies {
        if to.exists() {
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(from, to).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The log4j config file (also fixes the 2021 "Log4Shell" security hole in old versions).
pub fn logging_job(version: &VersionJson, meta: &Path) -> Option<(Job, String)> {
    let client = version.logging.as_ref()?.client.as_ref()?;
    let path = meta.join("assets").join("log_configs").join(&client.file.id);
    let arg = client.argument.replace("${path}", &path.to_string_lossy());
    Some((
        Job { url: client.file.url.clone(), path, sha1: Some(client.file.sha1.clone()), size: Some(client.file.size) },
        arg,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.3").unwrap(), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar");
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert!(maven_path("broken").is_none());
        assert_eq!(
            maven_path("net.minecraft:client:1.20.1-20230612:mappings@txt").unwrap(),
            "net/minecraft/client/1.20.1-20230612/client-1.20.1-20230612-mappings.txt"
        );
    }

    #[test]
    fn loader_libraries_replace_vanilla_ones() {
        let vanilla: VersionJson = serde_json::from_str(r#"{
            "id": "1.21", "mainClass": "net.minecraft.client.main.Main",
            "assetIndex": {"id": "17", "url": "u", "sha1": "s"},
            "downloads": {"client": {"url": "u"}},
            "arguments": {"game": ["--a"], "jvm": ["-Dx"]},
            "libraries": [{"name": "org.ow2.asm:asm:9.0"}, {"name": "com.mojang:brigadier:1.0"}]
        }"#).unwrap();
        let fabric: PartialVersion = serde_json::from_str(r#"{
            "id": "fabric-loader-0.16-1.21", "inheritsFrom": "1.21", "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries": [{"name": "org.ow2.asm:asm:9.7", "url": "https://maven.fabricmc.net/"}]
        }"#).unwrap();
        let merged = merge(&vanilla, fabric);
        let names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["org.ow2.asm:asm:9.7", "com.mojang:brigadier:1.0"]);
        assert_eq!(merged.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(merged.id, "1.21"); // game jar stays vanilla
        assert_eq!(merged.arguments.unwrap().jvm.len(), 2);
    }

    #[test]
    fn rules() {
        let rules: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#).unwrap();
        assert_eq!(rules_allow(Some(&rules)), os_name() != "osx");
        let demo: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#).unwrap();
        assert!(!rules_allow(Some(&demo)));
        assert!(rules_allow(None));
    }
}
