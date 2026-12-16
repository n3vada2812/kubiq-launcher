//! Stage 5: the compatibility checker.
//!
//! Before playing, every mod in an instance gets a color:
//! - 🟢 ok       – everything it needs is there
//! - 🟠 warn     – should start, but the authors know about problems
//! - 🔴 error    – the game will (almost certainly) not start
//! - ⚫ unknown  – the jar doesn't describe itself, so we can't tell
//!
//! What we check (all from the metadata in `modmeta.rs`, nothing is guessed from names):
//! - made for this loader?  (a Forge mod in a Fabric instance → red)
//! - every required mod installed, switched on and in a fitting version (incl. Minecraft/loader)
//! - nothing installed that the mod "breaks"/is "incompatible" with (→ red) or "conflicts"/
//!   is "discouraged" with (→ orange)
//! - the same mod installed twice
//! - a small built-in list of well-known conflicts that the mods don't declare themselves
//!   (`known_conflicts.json`)
//! The check only reads files; it never changes anything.

use crate::instances::{self, Loader};
use crate::modmeta::{self, DepKind, JarMeta, Kind, ModMeta, Req};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering::{self, Equal, Greater, Less};
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

// ───────────────────────── versions ─────────────────────────

/// Compares versions roughly like the loaders do: "1.10" > "1.9", "1.0-beta" < "1.0",
/// build info after "+" is ignored, a leading "v" too.
pub fn cmp_versions(a: &str, b: &str) -> Ordering {
    fn split(v: &str) -> (&str, Option<&str>) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let v = v.split('+').next().unwrap_or(v);
        match v.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (v, None),
        }
    }
    fn cmp_parts(a: &str, b: &str) -> Ordering {
        let (a, b): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
        for i in 0..a.len().max(b.len()) {
            let (x, y) = (a.get(i).copied().unwrap_or("0"), b.get(i).copied().unwrap_or("0"));
            let o = match (x.parse::<u64>(), y.parse::<u64>()) {
                (Ok(x), Ok(y)) => x.cmp(&y),
                (Ok(_), Err(_)) => Less, // numbers sort before words (semver rule)
                (Err(_), Ok(_)) => Greater,
                (Err(_), Err(_)) => x.cmp(y),
            };
            if o != Equal {
                return o;
            }
        }
        Equal
    }
    let ((ca, pa), (cb, pb)) = (split(a), split(b));
    match cmp_parts(ca, cb) {
        Equal => match (pa, pb) {
            (None, None) => Equal,
            (None, Some(_)) => Greater, // a release is newer than its betas
            (Some(_), None) => Less,
            (Some(x), Some(y)) => cmp_parts(x, y),
        },
        o => o,
    }
}

/// One Fabric condition like ">=0.90", "~1.21", "^2.0", "1.21.x" or "1.0.0".
fn fabric_single(pred: &str, v: &str) -> bool {
    let pred = pred.trim();
    if pred.is_empty() || pred == "*" {
        return true;
    }
    let (op, target) = ["<=", ">=", "<", ">", "=", "~", "^"]
        .iter()
        .find_map(|op| pred.strip_prefix(op).map(|rest| (*op, rest.trim())))
        .unwrap_or(("", pred));
    let core_of = |s: &str| s.split(['-', '+']).next().unwrap_or("").to_string();

    // Wildcards: "1.21.x" matches every 1.21.something.
    if matches!(op, "" | "=") {
        let want = core_of(target);
        let want: Vec<&str> = want.split('.').collect();
        if let Some(pos) = want.iter().position(|p| matches!(*p, "x" | "X" | "*")) {
            let have = core_of(v);
            let have: Vec<&str> = have.split('.').collect();
            return (0..pos).all(|i| cmp_versions(have.get(i).copied().unwrap_or("0"), want[i]) == Equal);
        }
    }
    let o = cmp_versions(v, target);
    match op {
        ">=" => o != Less,
        "<=" => o != Greater,
        ">" => o == Greater,
        "<" => o == Less,
        // "~1.21.3" = at least 1.21.3 but below 1.22; "^2.1" = at least 2.1 but below 3.
        "~" | "^" => {
            if o == Less {
                return false;
            }
            let nums: Vec<u64> = core_of(target).split('.').map(|p| p.parse().unwrap_or(0)).collect();
            let upper = if op == "~" && nums.len() >= 2 {
                format!("{}.{}", nums[0], nums[1] + 1)
            } else {
                format!("{}", nums.first().copied().unwrap_or(0) + 1)
            };
            cmp_versions(v, &upper) == Less
        }
        _ => o == Equal,
    }
}

pub fn fabric_matches(any_of: &[String], v: &str) -> bool {
    any_of.is_empty() || any_of.iter().any(|p| p.split_whitespace().all(|s| fabric_single(s, v)))
}

/// Compares versions the way Maven (and so Forge/NeoForge) does. Differs from `cmp_versions`
/// after a "-": only words like "beta" or "rc" make a pre-release there. "1.20.1-1.5.2-neoforge"
/// is NEWER than "1.20.1", and a trailing "-" means nothing ("[1.20.1-,)" = from 1.20.1 on).
/// The Aether: Redux asks for exactly that, and was wrongly red before (Better MC 4).
pub fn cmp_maven(a: &str, b: &str) -> Ordering {
    fn is_pre(q: &str) -> bool {
        let q = q.to_ascii_lowercase();
        let word: String = q.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        let rest_digit = q[word.len()..].chars().next().map_or(true, |c| !c.is_ascii_alphabetic());
        matches!(word.as_str(), "alpha" | "beta" | "milestone" | "rc" | "cr" | "snapshot" | "pre" | "preview")
            || (matches!(word.as_str(), "a" | "b" | "m") && rest_digit && q.len() > 1)
    }
    let norm = |v: &str| v.trim().trim_start_matches(['v', 'V']).split('+').next().unwrap_or("").trim_end_matches('-').to_string();
    let (a, b) = (norm(a), norm(b));
    let (ca, qa) = a.split_once('-').map_or((a.as_str(), None), |(c, q)| (c, Some(q)));
    let (cb, qb) = b.split_once('-').map_or((b.as_str(), None), |(c, q)| (c, Some(q)));
    match cmp_versions(ca, cb) {
        Equal => match (qa, qb) {
            (None, None) => Equal,
            (None, Some(q)) => if is_pre(q) { Greater } else { Less },
            (Some(q), None) => if is_pre(q) { Less } else { Greater },
            (Some(x), Some(y)) => match (is_pre(x), is_pre(y)) {
                (true, false) => Less,
                (false, true) => Greater,
                _ => cmp_maven(x, y),
            },
        },
        o => o,
    }
}

/// Maven ranges as Forge uses them: "[1.20,1.21)" (from 1.20, below 1.21), "[47,)" (47 or newer),
/// "[1.0]" (exactly), several ranges separated by commas = any of them.
pub fn maven_matches(spec: &str, v: &str) -> bool {
    let spec = spec.trim();
    if !spec.starts_with(['[', '(']) {
        return true; // "*", "" or a bare "1.0" – Forge treats those as "any version"
    }
    let mut rest = spec;
    while let Some(start) = rest.find(['[', '(']) {
        let Some(len) = rest[start..].find([']', ')']) else { return true };
        let end = start + len;
        let inner = &rest[start + 1..end];
        let (lo_inc, hi_inc) = (rest.as_bytes()[start] == b'[', rest.as_bytes()[end] == b']');
        let ok = match inner.split_once(',') {
            None => cmp_maven(v, inner) == Equal,
            Some((lo, hi)) => {
                let (lo, hi) = (lo.trim(), hi.trim());
                (lo.is_empty() || matches!((cmp_maven(v, lo), lo_inc), (Greater, _) | (Equal, true)))
                    && (hi.is_empty() || matches!((cmp_maven(v, hi), hi_inc), (Less, _) | (Equal, true)))
            }
        };
        if ok {
            return true;
        }
        rest = &rest[end + 1..];
    }
    false
}

/// Is the lowest version of a Maven range on the same Minecraft line as `game`? ("[1.21, 1.21.1)"
/// and "1.21.1" are both 1.21.x.)
fn same_line(req: &Req, game: &str) -> bool {
    let Req::Maven(spec) = req else { return false };
    let low = spec.trim().trim_start_matches(['[', '(']).split([',', ']', ')']).next().unwrap_or("").trim();
    let line = |v: &str| v.split('.').take(2).collect::<Vec<_>>().join(".");
    !low.is_empty() && line(low) == line(game)
}

/// Does `version` fit? Unknown versions count as fitting – we only complain when we're sure.
pub(crate) fn req_matches(req: &Req, version: Option<&str>) -> bool {
    match (req, version) {
        (Req::Any, _) | (_, None) => true,
        (Req::Fabric(list), Some(v)) => fabric_matches(list, v),
        (Req::Maven(spec), Some(v)) => maven_matches(spec, v),
    }
}

/// One Fabric condition for humans: ">=0.90" → "≥ 0.90", "1.2.3" → "genau 1.2.3".
fn fabric_piece_text(s: &str) -> String {
    // Fabric writes "~1.21.11" as ">=1.21.11- <1.21.12-" (the "-" lets pre-releases match): hide it.
    let s = s.strip_suffix('-').unwrap_or(s);
    if let Some(v) = s.strip_prefix(">=") {
        format!("≥ {v}")
    } else if let Some(v) = s.strip_prefix("<=") {
        format!("≤ {v}")
    } else if let Some(v) = s.strip_prefix('<') {
        tr!("unter {v}", "below {v}")
    } else if let Some(v) = s.strip_prefix('>') {
        tr!("über {v}", "above {v}")
    } else if s.starts_with(|c: char| c.is_ascii_digit()) && !s.contains(['x', 'X', '*']) {
        tr!("genau {s}", "exactly {s}")
    } else {
        s.to_string()
    }
}

/// Human-readable version requirement, e.g. "≥ 0.90" or "1.20 bis unter 1.21". Empty for "any".
fn describe_req(req: &Req) -> String {
    match req {
        Req::Any => String::new(),
        Req::Fabric(list) => {
            let parts: Vec<String> = list
                .iter()
                .filter(|p| !p.trim().is_empty() && p.trim() != "*")
                .map(|p| p.split_whitespace().map(fabric_piece_text).collect::<Vec<_>>().join(&tr!(" und ", " and ")))
                .collect();
            parts.join(&tr!(" oder ", " or "))
        }
        Req::Maven(spec) => {
            let s = spec.trim();
            let Some(inner) = s.strip_prefix(['[', '(']).and_then(|x| x.strip_suffix([']', ')'])) else { return String::new() };
            if inner.contains(['[', '(', ']', ')']) {
                return s.to_string(); // several ranges – show as written
            }
            let (lo_inc, hi_inc) = (s.starts_with('['), s.ends_with(']'));
            match inner.split_once(',') {
                None => tr!("genau {inner}", "exactly {inner}"),
                Some((lo, hi)) => match (lo.trim(), hi.trim()) {
                    ("", "") => String::new(),
                    (lo, "") => format!("{} {lo}", if lo_inc { "≥" } else { ">" }),
                    ("", hi) => format!("{} {hi}", if hi_inc { "≤" } else { "<" }),
                    (lo, hi) if hi_inc => tr!("{lo} bis {hi}", "{lo} to {hi}"),
                    (lo, hi) => tr!("{lo} bis unter {hi}", "{lo} to below {hi}"),
                },
            }
        }
    }
}

// ───────────────────────── report types ─────────────────────────

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Disabled,
    Unknown,
    Warn,
    Error,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warn,
    Error,
}

/// A one-click repair the UI can offer.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    /// "install" (target = Modrinth slug or project id), "enable" / "disable" (target = file name)
    /// or "loader" (switch the instance to the newest loader version, target unused)
    pub action: &'static str,
    pub target: String,
    pub label: String,
    /// For "install" that swaps a mod for a fitting version: the old file. The UI turns it off
    /// after installing, in case the install didn't replace it (jars Kubiq didn't install
    /// itself aren't in mods.json, so the installer can't know they belong to the same mod).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

impl Fix {
    /// Switch a mod off (renamed to .jar.disabled, nothing is deleted).
    fn disable(file: &str, name: &str) -> Fix {
        Fix { action: "disable", target: file.to_string(), label: tr!("{name} ausschalten", "Turn off {name}"), file: None }
    }

    /// Swap a mod for its version that fits this instance (Minecraft version, Java), from Modrinth.
    /// `check_mods` puts the real Modrinth project id in when mods.json knows the file.
    fn fitting_version(mod_id: &str, file: &str) -> Fix {
        Fix {
            action: "install",
            target: modrinth_slug(mod_id),
            label: tr!("Passende Version holen", "Get a fitting version"),
            file: Some(file.to_string()),
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Problem {
    pub level: Level,
    pub text: String,
    pub fix: Option<Fix>,
    /// Second way out, for "these two don't go together": `fix` turns off one mod, `alt` the
    /// other, and the player picks which one to keep.
    pub alt: Option<Fix>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModReport {
    pub file_name: String,
    pub status: Status,
    pub mod_id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub problems: Vec<Problem>,
}

/// One file in the mods folder.
#[derive(Clone)]
pub struct JarInfo {
    pub file_name: String,
    pub enabled: bool,
    pub meta: JarMeta,
}

// ───────────────────────── the rules ─────────────────────────

/// Which metadata kinds the instance's loader reads, best first.
fn accepted_kinds(loader: Loader, game: &str) -> Vec<Kind> {
    match loader {
        Loader::Fabric => vec![Kind::Fabric],
        // Quilt runs Fabric mods too.
        Loader::Quilt => vec![Kind::Quilt, Kind::Fabric],
        Loader::Forge if cmp_versions(game, "1.13") == Less => vec![Kind::LegacyForge],
        Loader::Forge => vec![Kind::Forge],
        // NeoForge still read Forge's mods.toml until Minecraft 1.20.4.
        Loader::NeoForge if cmp_versions(game, "1.20.5") == Less => vec![Kind::NeoForge, Kind::Forge],
        Loader::NeoForge => vec![Kind::NeoForge],
        Loader::Vanilla => Vec::new(),
    }
}

/// The descriptions in this jar that the loader will actually use.
fn chosen<'a>(metas: &'a [ModMeta], accepted: &[Kind]) -> Vec<&'a ModMeta> {
    for kind in accepted {
        let found: Vec<&ModMeta> = metas.iter().filter(|m| m.kind == *kind).collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

/// Something that counts as installed: a mod, something bundled in a mod, or the game/loader itself.
#[derive(Clone)]
struct Provider {
    name: String,
    version: Option<String>,
    /// File it lives in; None for Minecraft/loader/Java.
    file: Option<String>,
}

/// MixinExtras version that a Fabric Loader version ships inside itself (since 0.15.0),
/// so mods that "need mixinextras" are satisfied without a separate jar. Rounded down to
/// the first version each loader line shipped, which is what mods ask for in practice.
fn fabric_mixinextras(loader_version: &str) -> Option<&'static str> {
    if cmp_versions(loader_version, "0.17.0") != Ordering::Less {
        Some("0.5.0")
    } else if cmp_versions(loader_version, "0.16.0") != Ordering::Less {
        Some("0.4.1")
    } else if cmp_versions(loader_version, "0.15.0") != Ordering::Less {
        Some("0.3.2")
    } else {
        None
    }
}

/// Minecraft, the loader and Java are always "installed".
fn builtins(loader: Loader, game: &str, loader_version: Option<&str>, java: Option<u32>) -> Vec<(&'static str, &'static str, Option<String>)> {
    // Forge versions are stored as "1.20.1-47.4.28"; mods compare against "47.4.28".
    let lv = loader_version.map(|v| v.strip_prefix(&format!("{game}-")).unwrap_or(v).to_string());
    let mut list = vec![("minecraft", "Minecraft", Some(game.to_string())), ("java", "Java", java.map(|j| j.to_string()))];
    match loader {
        Loader::Fabric => {
            if let Some(mx) = lv.as_deref().and_then(fabric_mixinextras) {
                list.push(("mixinextras", crate::i18n::pick("MixinExtras (im Fabric Loader)", "MixinExtras (in Fabric Loader)"), Some(mx.to_string())));
            }
            list.push(("fabricloader", "Fabric Loader", lv));
        }
        Loader::Quilt => {
            list.push(("quilt_loader", "Quilt Loader", lv));
            list.push(("fabricloader", "Fabric Loader", None)); // Quilt pretends to be Fabric for Fabric mods
            list.push(("mixinextras", crate::i18n::pick("MixinExtras (im Quilt Loader)", "MixinExtras (in Quilt Loader)"), None));
        }
        Loader::Forge => {
            list.push(("forge", "Forge", lv));
            list.extend([("javafml", "Forge", None), ("fml", "Forge", None), ("mcp", "Minecraft", None)]);
        }
        Loader::NeoForge => {
            list.push(("neoforge", "NeoForge", lv));
            list.extend([("forge", "NeoForge", None), ("javafml", "NeoForge", None), ("fml", "NeoForge", None)]);
        }
        Loader::Vanilla => {}
    }
    list
}

/// Fabric API is one download that contains ~50 small modules ("fabric-networking-api-v1", …).
fn is_fabric_api_module(id: &str) -> bool {
    id == "fabric" || (id.starts_with("fabric-") && id != "fabric-language-kotlin")
}

/// Nicer name for a mod that isn't installed (we only know its id).
pub(crate) fn missing_name(id: &str) -> String {
    if is_fabric_api_module(id) || id == "fabric-api" {
        return "Fabric API".into();
    }
    match id {
        "cloth-config" | "cloth-config2" | "cloth_config" => "Cloth Config".into(),
        "architectury" => "Architectury API".into(),
        "fabric-language-kotlin" => "Fabric Language Kotlin".into(),
        "kotlinforforge" => "Kotlin for Forge".into(),
        "geckolib" => "GeckoLib".into(),
        "jei" => "JEI".into(),
        "rei" | "roughlyenoughitems" => "REI".into(),
        "emi" => "EMI".into(),
        "curios" => "Curios API".into(),
        "balm" | "balm-fabric" | "balm-forge" | "balm-neoforge" => "Balm".into(),
        "connectormod" => "Sinytra Connector".into(),
        "ftbquests" => "FTB Quests".into(),
        "ftblibrary" => "FTB Library".into(),
        "terrablender" => "TerraBlender".into(),
        "twilightforest" => "The Twilight Forest".into(),
        "temporalapi" => "Temporal API".into(),
        // "cloth_config" → "Cloth Config": a readable guess until the mod is installed.
        _ => id
            .split(['-', '_'])
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Our best guess for the Modrinth project of a missing mod: most mods use their id as slug.
pub(crate) fn modrinth_slug(id: &str) -> String {
    if is_fabric_api_module(id) {
        return "fabric-api".into();
    }
    match id {
        "cloth_config" | "cloth-config2" => "cloth-config".into(),
        "connectormod" => "connector".into(),
        "architectury" => "architectury-api".into(),
        "kotlinforforge" => "kotlin-for-forge".into(),
        "forgeconfigapiport" => "forge-config-api-port".into(),
        "supermartijn642corelib" => "supermartijn642s-core-lib".into(),
        // (Other wrong guesses are found by mods::resolve_mod when the fix is clicked.)
        _ => id.replace('_', "-"),
    }
}

#[derive(Deserialize, Clone)]
struct KnownConflict {
    mods: [String; 2],
    level: Level,
    text: String,
    /// English text (older entries may lack it, then the German one is shown).
    #[serde(default)]
    text_en: Option<String>,
}

impl KnownConflict {
    fn text(&self) -> String {
        match (&self.text_en, crate::i18n::german()) {
            (Some(en), false) => en.clone(),
            _ => self.text.clone(),
        }
    }
}

// ── Online list ──
// New conflicts are added to website/conflicts.json and reach every Kubiq without an update.
// Loaded from the cache file on start, refreshed from the website in the background; the
// built-in list always applies, the online one only adds pairs it doesn't have yet.

const ONLINE_URL: &str = "https://kubiq-launcher.pages.dev/conflicts.json";
static ONLINE: std::sync::RwLock<Vec<KnownConflict>> = std::sync::RwLock::new(Vec::new());

/// Parses and sanity-checks a downloaded list: bad entries are dropped, a broken or huge file
/// counts as empty (the website is trusted, but a cut-off download must not wreck the check).
fn parse_online(text: &str) -> Vec<KnownConflict> {
    if text.len() > 512 * 1024 {
        return Vec::new();
    }
    // Entry by entry, so one bad line (typo in a level) only drops that line.
    let raw: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    raw.into_iter()
        .filter_map(|v| serde_json::from_value::<KnownConflict>(v).ok())
        .filter(|c| !c.mods[0].is_empty() && !c.mods[1].is_empty() && c.mods[0] != c.mods[1])
        .filter(|c| c.text.len() <= 600 && c.text_en.as_ref().is_none_or(|t| t.len() <= 600))
        .take(2000)
        .collect()
}

fn online_cache(app: &AppHandle) -> Option<std::path::PathBuf> {
    crate::paths::data_dir(app).ok().map(|d| d.join("known-conflicts.json"))
}

/// On start: use the cached list right away, then fetch the newest one in the background.
pub fn start_online_list(app: AppHandle) {
    if let Some(text) = online_cache(&app).and_then(|p| std::fs::read_to_string(p).ok()) {
        *ONLINE.write().unwrap() = parse_online(&text);
    }
    tauri::async_runtime::spawn(async move {
        let Ok(value) = crate::download::get_json::<serde_json::Value>(ONLINE_URL).await else { return };
        let text = value.to_string();
        let list = parse_online(&text);
        if list.is_empty() {
            return;
        }
        if let Some(p) = online_cache(&app) {
            let _ = std::fs::write(p, &text);
        }
        *ONLINE.write().unwrap() = list;
    });
}

fn known_conflicts() -> Vec<KnownConflict> {
    let mut list: Vec<KnownConflict> = serde_json::from_str(include_str!("known_conflicts.json")).unwrap_or_default();
    let same = |a: &KnownConflict, b: &KnownConflict| {
        (a.mods[0] == b.mods[0] && a.mods[1] == b.mods[1]) || (a.mods[0] == b.mods[1] && a.mods[1] == b.mods[0])
    };
    for c in ONLINE.read().unwrap().iter() {
        if !list.iter().any(|b| same(b, c)) {
            list.push(c.clone());
        }
    }
    list
}

/// Changes whenever the online list changes, so cached mod checks are redone.
fn online_version() -> usize {
    ONLINE.read().map(|l| l.iter().map(|c| c.text.len() + c.mods[0].len() * 7 + c.mods[1].len() * 13).sum::<usize>() + l.len() * 1_000_003).unwrap_or(0)
}

/// The actual check. Pure function (no files, no network) so it can be tested directly.
/// `java` = major version of the Java this instance starts with (None = not known yet).
pub fn check(loader: Loader, game: &str, loader_version: Option<&str>, java: Option<u32>, jars: &[JarInfo]) -> Vec<ModReport> {
    let accepted = accepted_kinds(loader, game);
    let picked: Vec<Vec<&ModMeta>> = jars.iter().map(|j| chosen(&j.meta.own, &accepted)).collect();

    // 1. What is installed and switched on?
    let mut present: HashMap<String, Provider> = HashMap::new();
    let builtin = builtins(loader, game, loader_version, java);
    // MixinExtras inside the loader is only a fallback: a separately installed (newer) jar wins,
    // like in the real loader. So it is added after the jars, below.
    for (id, name, version) in builtin.iter().filter(|(id, _, _)| *id != "mixinextras") {
        present.insert(id.to_string(), Provider { name: name.to_string(), version: version.clone(), file: None });
    }
    // Sinytra Connector runs Fabric mods on Forge/NeoForge. With it, a Fabric jar is not
    // "the wrong loader" (the Cobblemon NeoForge pack ships CIT Resewn that way and starts fine).
    // Its download is a loader plugin with the real mod bundled inside (META-INF/jarjar, id
    // "connectormod" on Forge 1.20.1, "connector" on NeoForge 1.21.1), so
    // bundled copies count too.
    let connector = matches!(loader, Loader::Forge | Loader::NeoForge)
        && jars.iter().filter(|j| j.enabled).any(|j| j.meta.own.iter().chain(j.meta.nested.iter()).any(|m| m.id == "connectormod" || m.id == "connector"));
    let via_connector = |j: &JarInfo| connector && j.meta.own.iter().any(|m| m.kind == Kind::Fabric);
    let mut owners: HashMap<&str, Vec<usize>> = HashMap::new(); // mod id → jars that contain it (top level)
    for (i, jar) in jars.iter().enumerate().filter(|(_, j)| j.enabled) {
        for m in &picked[i] {
            owners.entry(m.id.as_str()).or_default().push(i);
            let provider = || Provider { name: m.name.clone(), version: m.version.clone(), file: Some(jar.file_name.clone()) };
            present.entry(m.id.clone()).or_insert_with(provider);
            for p in &m.provides {
                present.entry(p.clone()).or_insert_with(provider);
            }
        }
        // Fabric mods that Connector loads count as installed for the mods that need them.
        if picked[i].is_empty() && via_connector(jar) {
            for m in jar.meta.own.iter().filter(|m| m.kind == Kind::Fabric) {
                let provider = || Provider { name: m.name.clone(), version: m.version.clone(), file: Some(jar.file_name.clone()) };
                for id in std::iter::once(&m.id).chain(m.provides.iter()) {
                    present.entry(id.clone()).or_insert_with(provider);
                }
            }
        }
    }
    // Bundled mods only after all top-level ones, so a separately installed copy wins.
    // When several jars bundle the same library (Create and an addon both carry Porting Lib),
    // the loader takes the NEWEST bundled copy, so we do too. Before, the first jar's older
    // copy counted and Create was wrongly red ("needs Porting Lib 2.3.13, installed is 2.3.12").
    let mut from_nested: HashSet<String> = HashSet::new();
    for jar in jars.iter().filter(|j| j.enabled) {
        for m in jar.meta.nested.iter().filter(|m| accepted.contains(&m.kind)) {
            let provider = Provider { name: m.name.clone(), version: m.version.clone(), file: Some(jar.file_name.clone()) };
            for id in std::iter::once(&m.id).chain(m.provides.iter()) {
                let newer = match present.get(id) {
                    None => true,
                    Some(old) if from_nested.contains(id) => match (&old.version, &m.version) {
                        (Some(o), Some(n)) => cmp_versions(n, o) == Ordering::Greater,
                        (None, Some(_)) => true,
                        _ => false,
                    },
                    Some(_) => false, // a top-level jar or the loader itself: that one counts
                };
                if newer {
                    present.insert(id.clone(), provider.clone());
                    from_nested.insert(id.clone());
                }
            }
        }
    }
    for (id, name, version) in builtin.iter().filter(|(id, _, _)| *id == "mixinextras") {
        present.entry(id.to_string()).or_insert_with(|| Provider { name: name.to_string(), version: version.clone(), file: None });
    }
    // Switched off mods: (name, file) – to say "is there, but switched off".
    let mut disabled: HashMap<&str, (&str, &str)> = HashMap::new();
    for (i, jar) in jars.iter().enumerate().filter(|(_, j)| !j.enabled) {
        for m in &picked[i] {
            disabled.entry(m.id.as_str()).or_insert((m.name.as_str(), jar.file_name.as_str()));
        }
    }
    let is_builtin = |id: &str| builtin.iter().any(|(b, _, _)| *b == id);
    let conflicts = known_conflicts();

    // 2. Judge every jar.
    let mut reports = Vec::new();
    for (i, jar) in jars.iter().enumerate() {
        let first = picked[i].first().copied().or(jar.meta.own.first());
        let mut report = ModReport {
            file_name: jar.file_name.clone(),
            status: Status::Ok,
            mod_id: first.map(|m| m.id.clone()),
            name: first.map(|m| m.name.clone()),
            version: first.and_then(|m| m.version.clone()),
            problems: Vec::new(),
        };
        let mut problems: Vec<Problem> = Vec::new();
        // "Keep A or keep B" problems: text → second option, attached after the checks below.
        let mut alts: Vec<(String, Fix)> = Vec::new();
        let mut add = |level: Level, text: String, fix: Option<Fix>| {
            let p = Problem { level, text, fix, alt: None };
            if !problems.contains(&p) {
                problems.push(p);
            }
        };

        if !jar.enabled {
            // Switched off, but another mod carries its own copy in another version, and that one
            // is loaded now. Mods that check the version themselves stop the game (tested: REI with
            // Cloth Config 11 off and a bundled 13 in Better MC). Still "disabled", with a hint.
            for m in &picked[i] {
                let Some(p) = present.get(&m.id).filter(|_| from_nested.contains(&m.id)) else { continue };
                let (Some(theirs), Some(mine)) = (p.version.as_deref(), m.version.as_deref()) else { continue };
                if theirs != mine {
                    let inside = p.file.clone().unwrap_or_default();
                    report.problems.push(Problem {
                        level: Level::Warn,
                        text: tr!(
                            "{} ist aus, deshalb lädt das Spiel die Version {theirs} aus {inside} statt {mine}. Manche Mods mögen diese Version nicht.",
                            "{} is off, so the game loads version {theirs} from {inside} instead of {mine}. Some mods don't like that version.",
                            m.name
                        ),
                        fix: Some(Fix { action: "enable", target: jar.file_name.clone(), label: tr!("{} einschalten", "Switch on {}", m.name), file: None }),
                        alt: None,
                    });
                }
            }
            report.status = Status::Disabled;
            reports.push(report);
            continue;
        }
        let connected = picked[i].is_empty() && via_connector(jar);
        if connected {
            add(Level::Info, tr!("Ein Fabric-Mod, den Sinytra Connector hier lädt. Kubiq prüft ihn deshalb nicht weiter.", "A Fabric mod that Sinytra Connector loads here, so Kubiq doesn't check it further."), None);
        } else if picked[i].is_empty() {
            if jar.meta.own.is_empty() {
                add(Level::Info, tr!("Die Datei sagt nicht, was sie ist, deshalb kann Kubiq sie nicht prüfen.", "The file doesn't say what it is, so Kubiq can't check it."), None);
            } else {
                let mut kinds: Vec<&str> = jar.meta.own.iter().map(|m| m.kind.label()).collect();
                kinds.dedup();
                let name = report.name.clone().unwrap_or_else(|| jar.file_name.clone());
                let extra = if loader == Loader::NeoForge && kinds == ["Forge"] {
                    crate::i18n::pick(" NeoForge lädt ab Minecraft 1.20.5 keine Forge-Mods mehr.", " From Minecraft 1.20.5 on, NeoForge no longer loads Forge mods.")
                } else {
                    ""
                };
                // The loaders skip such a jar instead of stopping (tested: NeoForge logs "Skipping
                // jar … is a Fabric mod", Better MC 4 ships Fabric mods on Forge and starts). So the
                // game starts, the mod just isn't there: orange, not red.
                let text = tr!(
                    "{name} ist ein {}-Mod, diese Instanz nutzt aber {}. Er wird deshalb nicht geladen.{extra}",
                    "{name} is a {} mod, but this instance uses {}, so it won't be loaded.{extra}",
                    kinds.join("/"),
                    loader.label()
                );
                // Sinytra Connector runs Fabric mods on Forge 1.20.1 and NeoForge 1.21.1: install it,
                // or turn the mod off. Elsewhere only "turn off".
                let connector_fits = kinds.contains(&"Fabric")
                    && matches!((loader, game), (Loader::Forge, "1.20.1") | (Loader::NeoForge, "1.21.1"));
                if connector_fits {
                    alts.push((text.clone(), Fix::disable(&jar.file_name, &name)));
                    add(Level::Warn, text, Some(Fix { action: "install", target: "connector".into(), label: tr!("Sinytra Connector installieren", "Install Sinytra Connector"), file: None }));
                } else {
                    add(Level::Warn, text, Some(Fix::disable(&jar.file_name, &name)));
                }
            }
        }

        // The jar's classes were compiled for a newer Java than the game runs on → instant crash
        // ("UnsupportedClassVersionError"). Only checked for mods that belong to this loader.
        if let (Some(need), Some(have)) = (jar.meta.java, java) {
            if need > have && !picked[i].is_empty() {
                let name = report.name.clone().unwrap_or_else(|| jar.file_name.clone());
                let text = tr!("{name} braucht Java {need}, Minecraft {game} startet hier aber mit Java {have}. Nimm eine ältere Version des Mods.", "{name} needs Java {need}, but Minecraft {game} runs with Java {have} here. Use an older version of the mod.");
                // Modrinth's version for this Minecraft is built for the right Java; or switch it off.
                if let Some(m) = picked[i].first() {
                    alts.push((text.clone(), Fix::disable(&jar.file_name, &name)));
                    add(Level::Error, text, Some(Fix::fitting_version(&m.id, &jar.file_name)));
                } else {
                    add(Level::Error, text, None);
                }
            }
        }

        for m in &picked[i] {
            if let Some(others) = owners.get(m.id.as_str()).filter(|o| o.len() > 1) {
                let files: Vec<&str> = others.iter().filter(|&&o| o != i).map(|&o| jars[o].file_name.as_str()).collect();
                // Fabric and Quilt quietly load only the newest copy (tested), so that is just
                // untidy. Forge and NeoForge refuse to start with the same mod twice.
                let picks_newest = matches!(loader, Loader::Fabric | Loader::Quilt);
                let (level, text) = if picks_newest {
                    (Level::Warn, tr!("{} ist doppelt drin (auch: {}). Geladen wird nur die neueste, die andere kannst du ausschalten.", "{} is in there twice (also: {}). Only the newest one gets loaded, you can turn the other off.", m.name, files.join(", ")))
                } else {
                    (Level::Error, tr!("{} ist doppelt drin (auch: {}). Behalte nur eine.", "{} is in there twice (also: {}). Keep just one.", m.name, files.join(", ")))
                };
                // Same name twice, so the buttons name the files. Two options: switch off the
                // other copy, or this one.
                let other = files[0];
                alts.push((text.clone(), Fix::disable(&jar.file_name, &jar.file_name)));
                add(level, text, Some(Fix::disable(other, other)));
            }
            if m.server_only {
                add(Level::Warn, tr!("{} ist nur für Server und macht im Spiel selbst gar nichts.", "{} is server-only and doesn't do anything in the game itself.", m.name), None);
            }
            for d in &m.deps {
                if d.id == m.id {
                    continue;
                }
                let range = describe_req(&d.req);
                let spaced = if range.is_empty() { String::new() } else { format!(" {range}") };
                let found = present.get(&d.id);
                match d.kind {
                    DepKind::Required | DepKind::Optional => match found {
                        Some(p) if !req_matches(&d.req, p.version.as_deref()) => {
                            let have = p.version.clone().unwrap_or_default();
                            let text = if d.id == "minecraft" {
                                tr!("{} ist für Minecraft {range} gemacht, die Instanz hat {have}.", "{} is made for Minecraft {range}, the instance has {have}.", m.name)
                            } else if is_builtin(&d.id) {
                                tr!("{} braucht {}{spaced}, die Instanz hat {have}.", "{} needs {}{spaced}, the instance has {have}.", m.name, p.name)
                            } else {
                                tr!("{} braucht {}{spaced}, du hast {have}.", "{} needs {}{spaced}, you have {have}.", m.name, p.name)
                            };
                            // Mod loader too old → one click to the newest loader version.
                            let loader_fix = (p.file.is_none() && ["fabricloader", "quilt_loader", "forge", "neoforge"].contains(&d.id.as_str()))
                                .then(|| Fix { action: "loader", target: String::new(), label: tr!("{} aktualisieren", "Update {}", p.name), file: None });
                            // A mod that is too old: one click fetches the newest fitting version
                            // from Modrinth (it replaces the old file, and a separate copy wins
                            // over an old one bundled inside another mod). Not for Minecraft/Java.
                            let update_fix = (p.file.is_some() && !is_builtin(&d.id)).then(|| Fix {
                                action: "install",
                                target: modrinth_slug(&d.id),
                                label: tr!("{} aktualisieren", "Update {}", p.name),
                                // Only a jar of its own goes away, never a mod that merely bundles it.
                                file: p.file.clone().filter(|_| !from_nested.contains(&d.id)),
                            });
                            if d.id == "minecraft" {
                                // Made for another Minecraft version: get the version of this mod
                                // that fits, or switch it off. The player picks.
                                // NeoForge doesn't stop at a wrong Minecraft range (tested: JEI and Iris
                                // for "[1.21, 1.21.1)" load fine on 1.21.1), so within the same line
                                // (1.21.x) it is only orange there.
                                let soft = loader == Loader::NeoForge && same_line(&d.req, game);
                                let (level, text) = if soft {
                                    (Level::Warn, tr!("{} ist für Minecraft {range} gemacht, die Instanz hat {have}. NeoForge lädt ihn trotzdem, meistens klappt das.", "{} is made for Minecraft {range}, the instance has {have}. NeoForge loads it anyway, and that usually works.", m.name))
                                } else {
                                    (Level::Error, text)
                                };
                                alts.push((text.clone(), Fix::disable(&jar.file_name, &m.name)));
                                add(level, text, Some(Fix::fitting_version(&m.id, &jar.file_name)));
                                continue;
                            }
                            add(Level::Error, text, loader_fix.or(update_fix));
                        }
                        Some(_) => {}
                        None if d.kind == DepKind::Optional => {}
                        None => match disabled.get(d.id.as_str()) {
                            Some((name, file)) => add(
                                Level::Error,
                                tr!("{} braucht {name}, aber {name} ist ausgeschaltet.", "{} needs {name}, but {name} is turned off.", m.name),
                                Some(Fix { action: "enable", target: file.to_string(), label: tr!("{name} einschalten", "Switch on {name}"), file: None }),
                            ),
                            None => {
                                let name = missing_name(&d.id);
                                let fix = (!is_builtin(&d.id)).then(|| Fix {
                                    action: "install",
                                    target: modrinth_slug(&d.id),
                                    label: tr!("{name} installieren", "Install {name}"),
                                    file: None,
                                });
                                add(Level::Error, tr!("{} braucht {name}{spaced}, hast du aber nicht.", "{} needs {name}{spaced}, but you don't have it.", m.name), fix);
                            }
                        },
                    },
                    DepKind::Breaks | DepKind::Conflicts => {
                        let Some(p) = found.filter(|p| p.file.as_deref() != Some(jar.file_name.as_str())) else { continue };
                        if !req_matches(&d.req, p.version.as_deref()) {
                            continue;
                        }
                        let which = if d.id == "minecraft" || is_builtin(&d.id) {
                            format!("{} {}", p.name, p.version.clone().unwrap_or_default()).trim().to_string()
                        } else {
                            p.name.clone()
                        };
                        let text = if d.kind == DepKind::Breaks {
                            tr!("{} verträgt sich nicht mit {which}.", "{} doesn't work together with {which}.", m.name)
                        } else {
                            tr!("{} kann mit {which} Ärger machen (sagen die Entwickler).", "{} can act up with {which} (according to its devs).", m.name)
                        };
                        // Pick one: turn off this mod, or the other one (only if it is a jar of its own,
                        // not Minecraft, the loader or something bundled inside another mod).
                        let other_file = p.file.as_deref().filter(|_| !is_builtin(&d.id) && !from_nested.contains(&d.id));
                        let fix = other_file.map(|_| Fix::disable(&jar.file_name, &m.name));
                        if let Some(f) = other_file {
                            alts.push((text.clone(), Fix::disable(f, &p.name)));
                        }
                        add(if d.kind == DepKind::Breaks { Level::Error } else { Level::Warn }, text, fix);
                    }
                }
            }
            for c in &conflicts {
                let other = if c.mods[0] == m.id { &c.mods[1] } else if c.mods[1] == m.id { &c.mods[0] } else { continue };
                if let Some(&o) = owners.get(other.as_str()).and_then(|o| o.iter().find(|&&x| x != i)) {
                    let other_name = picked[o].first().map(|x| x.name.as_str()).unwrap_or(&jars[o].file_name);
                    alts.push((c.text(), Fix::disable(&jars[o].file_name, other_name)));
                    add(c.level, c.text(), Some(Fix::disable(&jar.file_name, &m.name)));
                }
            }
        }
        for (text, alt) in alts {
            if let Some(p) = problems.iter_mut().find(|p| p.text == text) {
                p.alt = Some(alt);
            }
        }

        report.status = if problems.iter().any(|p| p.level == Level::Error) {
            Status::Error
        } else if problems.iter().any(|p| p.level == Level::Warn) {
            Status::Warn
        } else if picked[i].is_empty() && !connected {
            Status::Unknown
        } else {
            Status::Ok
        };
        report.problems = problems;
        reports.push(report);
    }
    reports
}

/// Fabric Loader's dependency overrides (`config/fabric_loader_dependencies.json`): a modpack can
/// take dependencies out of a mod ("-depends"), add some ("+depends") or replace them ("depends").
/// The loader applies them before it checks anything, so we have to as well. Better MC (Fabric)
/// takes out mods it can't ship on Modrinth and shows its own "Missing Mods" window instead;
/// without this, Kubiq called the untouched pack broken.
/// Returns (mod id, dependency id) for every required dependency that was taken out.
pub fn apply_fabric_overrides(jars: &mut [JarInfo], json: &str) -> Vec<(String, String)> {
    let mut removed = Vec::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return removed };
    let Some(overrides) = v.get("overrides").and_then(|o| o.as_object()) else { return removed };
    let kinds = [("depends", DepKind::Required), ("breaks", DepKind::Breaks), ("conflicts", DepKind::Conflicts)];
    for jar in jars.iter_mut() {
        for m in jar.meta.own.iter_mut().chain(jar.meta.nested.iter_mut()).filter(|m| m.kind == Kind::Fabric) {
            let Some(rules) = overrides.get(&m.id).and_then(|r| r.as_object()) else { continue };
            for (key, kind) in kinds {
                let entries = |k: &str| rules.get(k).and_then(|x| x.as_object()).cloned();
                // "depends" replaces the whole list, "-depends" takes ids out, "+depends" adds.
                let replace = entries(key);
                let minus = entries(&format!("-{key}"));
                let plus = entries(&format!("+{key}"));
                let before: Vec<String> = m.deps.iter().filter(|d| d.kind == kind).map(|d| d.id.clone()).collect();
                if replace.is_some() {
                    m.deps.retain(|d| d.kind != kind);
                }
                if let Some(minus) = &minus {
                    m.deps.retain(|d| d.kind != kind || !minus.contains_key(&d.id));
                }
                for map in [replace, plus].into_iter().flatten() {
                    for (id, req) in map {
                        let id = id.to_lowercase();
                        m.deps.retain(|d| d.kind != kind || d.id != id);
                        let list = match req {
                            serde_json::Value::String(s) => vec![s],
                            serde_json::Value::Array(a) => a.into_iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                            _ => Vec::new(),
                        };
                        m.deps.push(modmeta::Dep { id, kind, req: Req::Fabric(list) });
                    }
                }
                if kind == DepKind::Required {
                    for id in before.into_iter().filter(|id| !m.deps.iter().any(|d| d.kind == kind && d.id == *id)) {
                        removed.push((m.id.clone(), id));
                    }
                }
            }
        }
    }
    removed
}

/// The instance's Fabric dependency overrides, if it has any. `mods` = its mods folder.
pub fn fabric_overrides(mods: &std::path::Path, loader: Loader) -> Option<String> {
    (loader == Loader::Fabric)
        .then(|| std::fs::read_to_string(mods.parent().unwrap_or(mods).join("config").join("fabric_loader_dependencies.json")).ok())
        .flatten()
}

/// The modpack took a dependency out (see apply_fabric_overrides) and it isn't installed: the game
/// starts, but that part of the mod may not work. Orange, with an install button.
fn add_overridden_missing(jars: &[JarInfo], removed: &[(String, String)], reports: &mut [ModReport]) {
    let installed: HashSet<&str> = jars
        .iter()
        .filter(|j| j.enabled)
        .flat_map(|j| j.meta.own.iter().chain(j.meta.nested.iter()))
        .flat_map(|m| std::iter::once(m.id.as_str()).chain(m.provides.iter().map(String::as_str)))
        .collect();
    for (mod_id, dep) in removed {
        if installed.contains(dep.as_str()) || ["minecraft", "java", "fabricloader"].contains(&dep.as_str()) {
            continue;
        }
        let Some(r) = reports.iter_mut().find(|r| r.status != Status::Disabled && r.mod_id.as_deref() == Some(mod_id)) else { continue };
        let (name, missing) = (r.name.clone().unwrap_or_else(|| mod_id.clone()), missing_name(dep));
        let p = Problem {
            level: Level::Warn,
            text: tr!(
                "{name} braucht eigentlich {missing}. Das Modpack hat diese Prüfung abgeschaltet, das Spiel startet also, aber Teile von {name} gehen ohne {missing} vielleicht nicht.",
                "{name} normally needs {missing}. The modpack switched that check off, so the game starts, but parts of {name} might not work without {missing}."
            ),
            fix: Some(Fix { action: "install", target: modrinth_slug(dep), label: tr!("{missing} installieren", "Install {missing}"), file: None }),
            alt: None,
        };
        if !r.problems.contains(&p) {
            r.problems.push(p);
        }
        if matches!(r.status, Status::Ok | Status::Unknown) {
            r.status = Status::Warn;
        }
    }
}

/// Which Java (major version) Minecraft `game` starts with in Kubiq. Mojang writes it into the
/// version file, which is on disk after the first launch. Before that we use the known ranges.
pub fn instance_java(meta: &std::path::Path, game: &str) -> Option<u32> {
    let file = meta.join("versions").join(game).join(format!("{game}.json"));
    let from_file = std::fs::read(&file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["javaVersion"]["majorVersion"].as_u64())
        .map(|v| v as u32);
    from_file.or_else(|| {
        if !game.starts_with("1.") {
            return None; // snapshots and the new year-based numbers: wait for the real file
        }
        Some(if cmp_versions(game, "1.17") == Less {
            8
        } else if cmp_versions(game, "1.18") == Less {
            16
        } else if cmp_versions(game, "1.20.5") == Less {
            17
        } else {
            21
        })
    })
}

/// Reads every jar in the mods folder (switched off ones too).
pub fn scan(dir: &std::path::Path) -> Vec<JarInfo> {
    let mut jars = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (file_name, enabled) = match name.strip_suffix(".disabled") {
            Some(base) => (base.to_string(), false),
            None => (name.clone(), true),
        };
        if !file_name.ends_with(".jar") {
            continue;
        }
        let meta = std::fs::File::open(entry.path())
            .map(|f| modmeta::read_jar(std::io::BufReader::new(f)))
            .unwrap_or_default();
        jars.push(JarInfo { file_name, enabled, meta });
    }
    jars
}

/// Everything the verdict depends on: Kubiq version (rules), message language, loader, Java and every file in
/// mods/ with size and change time. Same fingerprint = same result, no need to open the jars.
fn fingerprint(dir: &std::path::Path, instance: &instances::Instance, java: Option<u32>) -> String {
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            Some(format!("{}|{}|{t}", e.file_name().to_string_lossy(), m.len()))
        })
        .collect();
    files.sort();
    format!(
        "{}|{}|{:?}|{}|{:?}|{:?}
{}",
        format!("{}+{}", env!("CARGO_PKG_VERSION"), online_version()),
        if crate::i18n::german() { "de" } else { "en" },
        instance.loader,
        instance.game_version,
        instance.loader_version,
        java,
        files.join("
")
    )
}

#[derive(Serialize, Deserialize)]
struct CachedCheck {
    fingerprint: String,
    reports: serde_json::Value,
}

/// Two switched-on mods that both replace (@Overwrite) the same Minecraft method: orange on
/// both, naming the other mod. See mixin.rs. Disk work, call off the async threads.
fn add_mixin_conflicts(dir: &std::path::Path, jars: &[JarInfo], reports: &mut [ModReport]) {
    let mods: Vec<(String, Vec<crate::mixin::Overwrite>)> = jars
        .iter()
        .filter(|j| j.enabled)
        .filter_map(|j| {
            let file = std::fs::File::open(dir.join(&j.file_name)).ok()?;
            Some((j.file_name.clone(), crate::mixin::overwrites(std::io::BufReader::new(file))))
        })
        .collect();
    let name_of = |file: &str| {
        reports.iter().find(|r| r.file_name == file).and_then(|r| r.name.clone()).unwrap_or_else(|| file.trim_end_matches(".jar").to_string())
    };
    let mut add: Vec<(String, String)> = Vec::new();
    for (a, b, place) in crate::mixin::conflicts(&mods) {
        let (na, nb) = (name_of(&a), name_of(&b));
        add.push((a, tr!("{na} und {nb} ersetzen beide dieselbe Stelle in Minecraft ({place}). Nur eine kann gewinnen, die andere geht dort dann nicht.", "{na} and {nb} both replace the same part of Minecraft ({place}). Only one can win, so the other one won't work there.")));
        add.push((b, tr!("{nb} und {na} ersetzen beide dieselbe Stelle in Minecraft ({place}). Nur eine kann gewinnen, die andere geht dort dann nicht.", "{nb} and {na} both replace the same part of Minecraft ({place}). Only one can win, so the other one won't work there.")));
    }
    for (file, text) in add {
        if let Some(r) = reports.iter_mut().find(|r| r.file_name == file) {
            // No buttons here: usually both mods still work fine, so turning one off would do more harm.
            let p = Problem { level: Level::Warn, text, fix: None, alt: None };
            if !r.problems.contains(&p) {
                r.problems.push(p);
            }
            if matches!(r.status, Status::Ok | Status::Unknown) {
                r.status = Status::Warn;
            }
        }
    }
}

/// Tauri command: checks all mods of an instance. Vanilla → empty list.
/// Runs before every start, so the result is cached in the instance folder and reused while
/// nothing in mods/ changed (opening every jar, incl. nested ones, takes a few seconds).
#[tauri::command]
pub async fn check_mods(app: AppHandle, instance_id: String) -> Result<serde_json::Value, String> {
    let instance = instances::load(&app, &instance_id)?;
    if instance.loader == Loader::Vanilla {
        return Ok(serde_json::Value::Array(Vec::new()));
    }
    let dir = crate::paths::instances_dir(&app)?.join(&instance.id).join("minecraft").join("mods");
    let java = instance_java(&crate::paths::meta_dir(&app)?, &instance.game_version);
    // Next to instance.json, outside minecraft/, so exports and server builds never pick it up.
    let cache_file = crate::paths::instances_dir(&app)?.join(&instance.id).join("modcheck-cache.json");
    // Fabric applies a modpack's dependency overrides before checking, so we do too (and a
    // changed file must not reuse an old verdict).
    let overrides = fabric_overrides(&dir, instance.loader);
    let print = format!("{}\n{}", fingerprint(&dir, &instance, java), overrides.as_deref().unwrap_or(""));
    if let Some(hit) = std::fs::read_to_string(&cache_file)
        .ok()
        .and_then(|t| serde_json::from_str::<CachedCheck>(&t).ok())
        .filter(|c| c.fingerprint == print)
    {
        return Ok(hit.reports);
    }
    // Opening 100+ zip files is slow-ish disk work – keep it off the async threads.
    let (loader, game, loader_version) = (instance.loader, instance.game_version.clone(), instance.loader_version.clone());
    let reports = tokio::task::spawn_blocking(move || {
        let mut jars = scan(&dir);
        let removed = overrides.map(|o| apply_fabric_overrides(&mut jars, &o)).unwrap_or_default();
        let mut reports = check(loader, &game, loader_version.as_deref(), java, &jars);
        add_overridden_missing(&jars, &removed, &mut reports);
        add_mixin_conflicts(&dir, &jars, &mut reports);
        // "Get a fitting version" guesses the Modrinth slug from the mod id. When Kubiq
        // installed the old file itself, mods.json knows the real project: use that.
        let projects: HashMap<String, String> =
            crate::mods::read_index(&dir).into_iter().filter_map(|e| Some((e.file_name, e.project_id?))).collect();
        for fix in reports.iter_mut().flat_map(|r| r.problems.iter_mut()).flat_map(|p| p.fix.iter_mut().chain(p.alt.iter_mut())) {
            if let Some(project) = fix.file.as_ref().filter(|_| fix.action == "install").and_then(|f| projects.get(f)) {
                fix.target = project.clone();
            }
        }
        reports
    })
    .await
    .map_err(|e| e.to_string())?;
    // Remember the verdict for the colored stripe on the library tile.
    let count = |s: Status| reports.iter().filter(|r| r.status == s).count() as u32;
    let summary = instances::CheckSummary { errors: count(Status::Error), warnings: count(Status::Warn) };
    if let Ok(mut fresh) = instances::load(&app, &instance_id) {
        fresh.last_check = Some(summary);
        let _ = instances::save(&app, &fresh);
    }
    let reports = serde_json::to_value(&reports).map_err(|e| e.to_string())?;
    let cached = CachedCheck { fingerprint: print, reports: reports.clone() };
    let _ = std::fs::write(&cache_file, serde_json::to_string(&cached).unwrap_or_default());
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modmeta::Dep;

    #[test]
    fn fabric_loader_provides_mixinextras() {
        assert_eq!(fabric_mixinextras("0.20.1"), Some("0.5.0"));
        assert_eq!(fabric_mixinextras("0.15.11"), Some("0.3.2"));
        assert_eq!(fabric_mixinextras("0.14.21"), None);
        let b = builtins(Loader::Fabric, "1.21.11", Some("0.20.1"), Some(21));
        assert!(b.iter().any(|(id, _, v)| *id == "mixinextras" && v.as_deref() == Some("0.5.0")));
    }

    #[test]
    fn compares_versions() {
        assert_eq!(cmp_versions("1.10", "1.9"), Greater);
        assert_eq!(cmp_versions("1.21", "1.21.0"), Equal);
        assert_eq!(cmp_versions("1.0.0-beta.2", "1.0.0"), Less);
        assert_eq!(cmp_versions("0.141.7+1.21.11", "0.141.7"), Equal);
        assert_eq!(cmp_versions("v2.0", "1.9"), Greater);
    }

    #[test]
    fn fabric_predicates() {
        let m = |p: &str, v: &str| fabric_matches(&[p.to_string()], v);
        assert!(m(">=0.90.0", "0.141.7+1.21.11"));
        assert!(!m(">=0.90.0", "0.89.1"));
        assert!(m("~1.21", "1.21.11"));
        assert!(!m("~1.21", "1.22"));
        assert!(m("1.21.x", "1.21.11"));
        assert!(!m("1.21.x", "1.20.1"));
        assert!(m(">=1.20 <1.21", "1.20.4"));
        assert!(!m(">=1.20 <1.21", "1.21"));
        assert!(m("^2.1", "2.9"));
        assert!(!m("^2.1", "3.0"));
        assert!(m("*", "anything"));
        assert!(fabric_matches(&["1.20.1".into(), "1.21.x".into()], "1.21.1"));
    }

    #[test]
    fn maven_ranges() {
        crate::i18n::set_language("de".into());
        assert!(maven_matches("[47,)", "47.4.28"));
        assert!(!maven_matches("[48,)", "47.4.28"));
        assert!(maven_matches("[1.20,1.21)", "1.20.1"));
        assert!(!maven_matches("[1.20,1.21)", "1.21"));
        assert!(maven_matches("[1.20.1]", "1.20.1"));
        assert!(maven_matches("(,1.0],[2.0,)", "2.5"));
        assert!(!maven_matches("(,1.0],[2.0,)", "1.5"));
        assert!(maven_matches("*", "1.0"));
        assert_eq!(describe_req(&Req::Maven("[1.20,1.21)".into())), "1.20 bis unter 1.21");
        assert_eq!(describe_req(&Req::Maven("[47,)".into())), "≥ 47");
        // Fabric API's "~1.21.11" arrives as ">=1.21.11- <1.21.12-": no stray dash in the text.
        assert_eq!(fabric_piece_text(">=1.21.11-"), "≥ 1.21.11");
    }

    pub(super) fn fabric_mod(id: &str, version: &str, deps: Vec<(&str, DepKind, &str)>) -> ModMeta {
        ModMeta {
            kind: Kind::Fabric,
            id: id.into(),
            name: id.into(),
            version: Some(version.into()),
            deps: deps.into_iter().map(|(d, kind, r)| Dep { id: d.into(), kind, req: Req::Fabric(vec![r.into()]) }).collect(),
            provides: Vec::new(),
            server_only: false,
            info: Default::default(),
        }
    }

    pub(super) fn jar(file: &str, enabled: bool, own: Vec<ModMeta>) -> JarInfo {
        JarInfo { file_name: file.into(), enabled, meta: JarMeta { own, ..Default::default() } }
    }

    fn run(jars: &[JarInfo]) -> HashMap<String, ModReport> {
        check(Loader::Fabric, "1.21.11", Some("0.17.2"), Some(21), jars).into_iter().map(|r| (r.file_name.clone(), r)).collect()
    }

    #[test]
    fn finds_missing_and_wrong_versions() {
        let r = run(&[
            jar("a.jar", true, vec![fabric_mod("a", "1.0", vec![("fabric-api", DepKind::Required, ">=0.90"), ("minecraft", DepKind::Required, "~1.21")])]),
            jar("b.jar", true, vec![fabric_mod("b", "1.0", vec![("minecraft", DepKind::Required, "1.20.x")])]),
            jar("c.jar", true, vec![fabric_mod("c", "1.0", vec![("fabricloader", DepKind::Required, ">=0.16")])]),
        ]);
        assert_eq!(r["a.jar"].status, Status::Error);
        let fix = r["a.jar"].problems[0].fix.as_ref().unwrap();
        assert_eq!((fix.action, fix.target.as_str()), ("install", "fabric-api"));
        assert_eq!(r["b.jar"].status, Status::Error); // made for 1.20
        assert_eq!(r["c.jar"].status, Status::Ok);
    }

    #[test]
    fn java_too_old() {
        let mut new = jar("new.jar", true, vec![fabric_mod("new", "1", vec![])]);
        new.meta.java = Some(25);
        let mut fine = jar("fine.jar", true, vec![fabric_mod("fine", "1", vec![("java", DepKind::Required, ">=17")])]);
        fine.meta.java = Some(17);
        let wants = jar("wants.jar", true, vec![fabric_mod("wants", "1", vec![("java", DepKind::Required, ">=22")])]);
        let r = run(&[new, fine, wants]);
        assert_eq!(r["new.jar"].status, Status::Error);
        assert!(r["new.jar"].problems[0].text.contains("Java 25"));
        assert_eq!(r["fine.jar"].status, Status::Ok);
        assert_eq!(r["wants.jar"].status, Status::Error);
        let meta = std::path::Path::new("does-not-exist");
        assert_eq!(instance_java(meta, "1.12.2"), Some(8));
        assert_eq!(instance_java(meta, "1.20.1"), Some(17));
        assert_eq!(instance_java(meta, "1.21.1"), Some(21));
        assert_eq!(instance_java(meta, "26.3"), None);
    }

    #[test]
    fn nested_fabric_api_modules_count() {
        let mut api = jar("fabric-api.jar", true, vec![fabric_mod("fabric-api", "0.141.7", vec![])]);
        api.meta.nested.push(fabric_mod("fabric-networking-api-v1", "4.0.0", vec![]));
        let r = run(&[api, jar("m.jar", true, vec![fabric_mod("m", "1", vec![("fabric-networking-api-v1", DepKind::Required, "*")])])]);
        assert_eq!(r["m.jar"].status, Status::Ok);
    }

    #[test]
    fn newest_bundled_copy_counts() {
        // An addon bundles an older Porting Lib, Create the newer one it needs (real case: Create 6).
        let mut addon = jar("addon.jar", true, vec![fabric_mod("addon", "1", vec![])]);
        addon.meta.nested.push(fabric_mod("porting_lib_base", "2.3.12+1.20.1", vec![]));
        let mut create = jar("create.jar", true, vec![fabric_mod("create", "6.0.8", vec![("porting_lib_base", DepKind::Required, ">=2.3.13+1.20.1")])]);
        create.meta.nested.push(fabric_mod("porting_lib_base", "2.3.13+1.20.1", vec![]));
        assert_eq!(run(&[addon, create])["create.jar"].status, Status::Ok);
    }

    #[test]
    fn breaks_conflicts_duplicates_disabled_and_loader() {
        crate::i18n::set_language("de".into()); // the texts below are matched in German
        let r = run(&[
            jar("sodium.jar", true, vec![fabric_mod("sodium", "0.8", vec![("optifabric", DepKind::Breaks, "*")])]),
            jar("optifabric.jar", true, vec![fabric_mod("optifabric", "1.0", vec![])]),
            jar("x1.jar", true, vec![fabric_mod("x", "1", vec![("y", DepKind::Conflicts, "*")])]),
            jar("x2.jar", true, vec![fabric_mod("x", "2", vec![])]),
            jar("y.jar", true, vec![fabric_mod("y", "1", vec![])]),
            jar("needs-off.jar", true, vec![fabric_mod("n", "1", vec![("off", DepKind::Required, "*")])]),
            jar("off.jar", false, vec![fabric_mod("off", "1", vec![])]),
            jar("forge-mod.jar", true, vec![ModMeta { kind: Kind::Forge, ..fabric_mod("fm", "1", vec![]) }]),
            jar("lib.jar", true, vec![]),
        ]);
        assert_eq!(r["sodium.jar"].status, Status::Error);
        assert_eq!(r["optifabric.jar"].status, Status::Error); // from the known-conflicts list
        // Duplicate (+ a conflict warning): Fabric just loads the newest copy, so orange.
        assert_eq!(r["x1.jar"].status, Status::Warn);
        assert_eq!(r["x2.jar"].status, Status::Warn);
        assert_eq!(r["needs-off.jar"].problems[0].fix.as_ref().unwrap().action, "enable");
        assert_eq!(r["off.jar"].status, Status::Disabled);
        assert_eq!(r["forge-mod.jar"].status, Status::Warn); // Fabric skips it ("Found 1 non-fabric mod"), no crash
        assert_eq!(r["lib.jar"].status, Status::Unknown);

        // Every "these two don't go together" problem offers both ways out.
        let pair = |file: &str, text: &str| {
            let p = r[file].problems.iter().find(|p| p.text.contains(text)).unwrap_or_else(|| panic!("{file}: {text}"));
            let (f, a) = (p.fix.as_ref().unwrap(), p.alt.as_ref().unwrap());
            assert_eq!((f.action, a.action), ("disable", "disable"));
            (f.target.clone(), a.target.clone())
        };
        assert_eq!(pair("sodium.jar", "verträgt sich nicht"), ("sodium.jar".into(), "optifabric.jar".into()));
        assert_eq!(pair("optifabric.jar", "Nimm nur einen"), ("optifabric.jar".into(), "sodium.jar".into()));
        assert_eq!(pair("x1.jar", "doppelt"), ("x2.jar".into(), "x1.jar".into()));
        assert_eq!(pair("x1.jar", "Ärger"), ("x1.jar".into(), "y.jar".into()));
        // Needing a switched-off mod has one clear fix, no choice.
        assert!(r["needs-off.jar"].problems[0].alt.is_none());
    }

    #[test]
    fn wrong_minecraft_offers_fitting_version_or_off() {
        let r = run(&[jar("old_mod-1.0.jar", true, vec![fabric_mod("old_mod", "1", vec![("minecraft", DepKind::Required, "1.20.x")])])]);
        let p = &r["old_mod-1.0.jar"].problems[0];
        let (fix, alt) = (p.fix.as_ref().unwrap(), p.alt.as_ref().unwrap());
        assert_eq!((fix.action, fix.target.as_str(), fix.file.as_deref()), ("install", "old-mod", Some("old_mod-1.0.jar")));
        assert_eq!((alt.action, alt.target.as_str()), ("disable", "old_mod-1.0.jar"));
    }

    #[test]
    fn forge_duplicates_are_red() {
        let forge = |id: &str, v: &str| ModMeta { kind: Kind::Forge, ..fabric_mod(id, v, vec![]) };
        let r: HashMap<String, ModReport> = check(Loader::Forge, "1.20.1", Some("47.3.0"), Some(17), &[
            jar("jei-1.jar", true, vec![forge("jei", "1")]),
            jar("jei-2.jar", true, vec![forge("jei", "2")]),
        ])
        .into_iter()
        .map(|r| (r.file_name.clone(), r))
        .collect();
        assert_eq!(r["jei-1.jar"].status, Status::Error);
        assert!(r["jei-1.jar"].problems[0].alt.is_some());
    }

    #[test]
    fn no_choice_against_minecraft_or_bundled_mods() {
        let mut host = jar("host.jar", true, vec![fabric_mod("host", "1", vec![])]);
        host.meta.nested.push(fabric_mod("lib", "1", vec![]));
        let r = run(&[host, jar("a.jar", true, vec![fabric_mod("a", "1", vec![("lib", DepKind::Breaks, "*"), ("minecraft", DepKind::Breaks, "*")])])]);
        assert_eq!(r["a.jar"].status, Status::Error);
        assert!(r["a.jar"].problems.iter().all(|p| p.fix.is_none() && p.alt.is_none()));
    }

    #[test]
    fn conflicts_are_orange() {
        let r = run(&[
            jar("x.jar", true, vec![fabric_mod("x", "1", vec![("y", DepKind::Conflicts, "<2")])]),
            jar("y.jar", true, vec![fabric_mod("y", "1.5", vec![])]),
        ]);
        assert_eq!(r["x.jar"].status, Status::Warn);
        assert_eq!(r["y.jar"].status, Status::Ok);
    }
}

#[cfg(test)]
mod online_tests {
    use super::*;
    use super::tests::{fabric_mod, jar};
    use crate::modmeta::Dep;

    #[test]
    fn online_list_is_checked() {
        let text = r#"[
          {"mods":["a","b"],"level":"warn","text":"A und B","text_en":"A and B"},
          {"mods":["c","c"],"level":"error","text":"same mod twice"},
          {"mods":["d","e"],"level":"nonsense","text":"bad level"}
        ]"#;
        // The same-mod pair and the unknown level are dropped, the good entry stays.
        let list = parse_online(text);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].text_en.as_deref(), Some("A and B"));
        assert!(parse_online("not json").is_empty());
    }

    #[test]
    fn builtin_list_parses_with_english() {
        let list: Vec<KnownConflict> = serde_json::from_str(include_str!("known_conflicts.json")).unwrap();
        assert!(list.len() >= 9);
        assert!(list.iter().all(|c| c.text_en.is_some()));
        assert_eq!(parse_online(include_str!("../../website/conflicts.json")).len(), list.len());
    }

    #[test]
    fn maven_versions_like_forge() {
        // The Aether: Redux asks "[1.20.1-,)", The Aether is "1.20.1-1.5.2-neoforge" (Better MC 4).
        assert!(maven_matches("[1.20.1-,)", "1.20.1-1.5.2-neoforge"));
        assert!(maven_matches("[1.20.1-,)", "1.20.1"));
        assert!(!maven_matches("[1.20.1-,)", "1.19.2-1.0"));
        // Words like beta/rc/snapshot still make a pre-release.
        assert_eq!(cmp_maven("1.0-beta.2", "1.0"), Less);
        assert_eq!(cmp_maven("1.0-SNAPSHOT", "1.0"), Less);
        assert_eq!(cmp_maven("1.0-rc1", "1.0-beta3"), Greater);
        assert_eq!(cmp_maven("2001.4.14", "2001.4.9"), Greater);
        assert!(!maven_matches("[1.21, 1.21.1)", "1.21.1"));
    }

    fn forge_mod(kind: Kind, id: &str, version: &str, deps: Vec<(&str, &str)>) -> ModMeta {
        ModMeta {
            kind,
            id: id.into(),
            name: id.into(),
            version: Some(version.into()),
            deps: deps.into_iter().map(|(d, r)| Dep { id: d.into(), kind: DepKind::Required, req: Req::Maven(r.into()) }).collect(),
            provides: Vec::new(),
            server_only: false,
            info: Default::default(),
        }
    }

    #[test]
    fn neoforge_minecraft_range_is_orange_within_the_line() {
        crate::i18n::set_language("en".into());
        let jars = [
            jar("jei.jar", true, vec![forge_mod(Kind::NeoForge, "jei", "19.70", vec![("minecraft", "[1.21, 1.21.1)")])]),
            jar("old.jar", true, vec![forge_mod(Kind::NeoForge, "old", "1.0", vec![("minecraft", "[1.20.4,1.20.5)")])]),
        ];
        let r: HashMap<String, ModReport> = check(Loader::NeoForge, "1.21.1", Some("21.1.264"), Some(21), &jars).into_iter().map(|r| (r.file_name.clone(), r)).collect();
        assert_eq!(r["jei.jar"].status, Status::Warn, "{:?}", r["jei.jar"].problems);
        assert_eq!(r["old.jar"].status, Status::Error);
        // Forge itself does stop there.
        let forge = [jar("jei.jar", true, vec![forge_mod(Kind::Forge, "jei", "15", vec![("minecraft", "[1.20, 1.20.1)")])])];
        assert_eq!(check(Loader::Forge, "1.20.1", Some("47.4.20"), Some(17), &forge)[0].status, Status::Error);
    }

    #[test]
    fn fabric_mods_run_through_connector() {
        crate::i18n::set_language("en".into());
        let connector = || jar("connector.jar", true, vec![forge_mod(Kind::NeoForge, "connectormod", "2.0", vec![])]);
        let cit = || jar("citresewn.jar", true, vec![fabric_mod("citresewn", "1.2.2", vec![("fabric-api", DepKind::Required, "*")])]);
        let patch = || jar("patch.jar", true, vec![forge_mod(Kind::NeoForge, "patch", "1.0", vec![("citresewn", "[1.2,)")])]);
        let with: HashMap<String, ModReport> =
            check(Loader::NeoForge, "1.21.1", None, Some(21), &[connector(), cit(), patch()]).into_iter().map(|r| (r.file_name.clone(), r)).collect();
        assert_eq!(with["citresewn.jar"].status, Status::Ok, "{:?}", with["citresewn.jar"].problems);
        assert_eq!(with["patch.jar"].status, Status::Ok, "{:?}", with["patch.jar"].problems);
        let without: HashMap<String, ModReport> =
            check(Loader::NeoForge, "1.21.1", None, Some(21), &[cit(), patch()]).into_iter().map(|r| (r.file_name.clone(), r)).collect();
        assert_ne!(without["citresewn.jar"].status, Status::Ok);
        assert_eq!(without["patch.jar"].status, Status::Error);
    }

    #[test]
    fn fabric_dependency_overrides() {
        crate::i18n::set_language("en".into());
        // Like Better MC: the pack takes TerraBlender out of Climate Rivers.
        let mut jars = vec![
            jar("rivers.jar", true, vec![fabric_mod("climaterivers", "20.1", vec![("terrablender", DepKind::Required, "*"), ("minecraft", DepKind::Required, "1.21.11")])]),
            jar("other.jar", true, vec![fabric_mod("other", "1.0", vec![("lib", DepKind::Required, ">=2")])]),
            jar("lib.jar", true, vec![fabric_mod("lib", "1.0", vec![])]),
        ];
        let json = r#"{"version":1,"overrides":{
            "climaterivers":{"-depends":{"terrablender":"IGNORED"}},
            "other":{"depends":{"lib":">=1"},"+breaks":{"lib":"<0.5"}}}}"#;
        let removed = apply_fabric_overrides(&mut jars, json);
        assert_eq!(removed, vec![("climaterivers".to_string(), "terrablender".to_string())]);
        let mut reports = check(Loader::Fabric, "1.21.11", Some("0.17.2"), Some(21), &jars);
        add_overridden_missing(&jars, &removed, &mut reports);
        let r: HashMap<String, ModReport> = reports.into_iter().map(|r| (r.file_name.clone(), r)).collect();
        // Not red any more (the game starts), but orange with an install button.
        assert_eq!(r["rivers.jar"].status, Status::Warn, "{:?}", r["rivers.jar"].problems);
        assert_eq!(r["rivers.jar"].problems[0].fix.as_ref().unwrap().target, "terrablender");
        // "depends" replaced the old ">=2" with ">=1", so lib 1.0 fits now.
        assert_eq!(r["other.jar"].status, Status::Ok, "{:?}", r["other.jar"].problems);
        // Broken JSON changes nothing.
        assert!(apply_fabric_overrides(&mut jars, "nope").is_empty());
    }
}
