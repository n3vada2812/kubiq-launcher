//! Reads what a mod jar says about itself.
//!
//! Every loader wants a small description file inside the jar:
//! - Fabric:   `fabric.mod.json`              (id, version, depends / breaks / conflicts)
//! - Quilt:    `quilt.mod.json`               (same idea, different layout)
//! - Forge:    `META-INF/mods.toml`           ([[mods]] + [[dependencies.<id>]] with Maven ranges)
//! - NeoForge: `META-INF/neoforge.mods.toml`  (same as Forge, plus `type = "incompatible"` …)
//! - Forge ≤ 1.12: `mcmod.info`               (JSON, only lists required mods – if at all)
//!
//! Mods can also carry other mods inside them ("jar-in-jar", e.g. Fabric API is ~50 small mods
//! in one file). Those count as installed too, so we read them recursively.
//! This module only parses; the rules live in `compat.rs`.

use serde_json::Value;
use std::io::{Cursor, Read, Seek};
use zip::ZipArchive;

/// Which description file a piece of metadata came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    /// Forge 1.12 and older (`mcmod.info`).
    LegacyForge,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Fabric => "Fabric",
            Kind::Quilt => "Quilt",
            Kind::Forge => "Forge",
            Kind::NeoForge => "NeoForge",
            Kind::LegacyForge => crate::i18n::pick("altes Forge (1.12 und älter)", "old Forge (1.12 and older)"),
        }
    }
}

/// A version requirement, in the notation the mod used.
#[derive(Clone, Debug, PartialEq)]
pub enum Req {
    Any,
    /// Fabric/Quilt style: the list is "any of", each entry may hold several space-separated
    /// conditions that must all be true, e.g. `[">=0.90 <1.0", "2.x"]`.
    Fabric(Vec<String>),
    /// Forge/NeoForge Maven range, e.g. `[1.20,1.21)` or `[47,)`.
    Maven(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepKind {
    /// Must be installed (in a fitting version).
    Required,
    /// Doesn't have to be there – but if it is, the version must fit.
    Optional,
    /// Must NOT be installed ("breaks" / "incompatible"): the game won't start.
    Breaks,
    /// Works, but the authors know about problems ("conflicts" / "discouraged").
    Conflicts,
}

#[derive(Clone, Debug)]
pub struct Dep {
    pub id: String,
    pub kind: DepKind,
    pub req: Req,
}

#[derive(Clone, Debug)]
pub struct ModMeta {
    pub kind: Kind,
    /// Lower-case mod id, e.g. "sodium".
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub deps: Vec<Dep>,
    /// Other ids this mod also counts as (Fabric/Quilt "provides").
    pub provides: Vec<String>,
    /// Fabric/Quilt mods marked as server-only.
    pub server_only: bool,
    /// Only for showing the mod to the player (mod inspector), not used by the checker.
    pub info: ModInfo,
}

/// Human-facing details from the mod's own description file.
#[derive(Clone, Debug, Default)]
pub struct ModInfo {
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub homepage: Option<String>,
    /// Path of the icon image inside the jar, e.g. "assets/sodium/icon.png".
    pub icon: Option<String>,
}

/// Names from a list that may hold plain strings or objects with a "name" (Fabric authors).
fn names(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().or_else(|| get_str(x, "name")).map(String::from)).collect(),
        Some(Value::String(s)) => s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect(),
        Some(Value::Object(o)) => o.keys().cloned().collect(), // Quilt: { "Name": "Owner" }
        _ => Vec::new(),
    }
}

/// Fabric/Quilt icons: a path, or { "16": "...", "128": "..." } → the biggest one.
fn icon_path(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => o.iter().max_by_key(|(k, _)| k.parse::<u32>().unwrap_or(0)).and_then(|(_, p)| p.as_str().map(String::from)),
        _ => None,
    }
}

fn clean(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty() && !s.contains("${")).map(String::from)
}

/// Everything found in one jar: its own descriptions (possibly several, e.g. a jar made for
/// both Forge and NeoForge) and all mods bundled inside it.
#[derive(Clone, Debug, Default)]
pub struct JarMeta {
    pub own: Vec<ModMeta>,
    pub nested: Vec<ModMeta>,
    /// Lowest Java version that can load this jar's own classes (from the class file header),
    /// e.g. 21 for a mod compiled for Java 21. None if the jar has no classes.
    pub java: Option<u32>,
    /// Top-level packages of the jar's classes, e.g. "me/jellysquid/mods". Lets the crash
    /// explainer find which mod a line in a stack trace belongs to.
    pub packages: Vec<String>,
}

/// Reads a jar. Broken or non-zip files simply give an empty result (shown as "unknown").
pub fn read_jar<R: Read + Seek>(reader: R) -> JarMeta {
    read_jar_at(reader, 0)
}

fn read_jar_at<R: Read + Seek>(reader: R, depth: u8) -> JarMeta {
    let Ok(mut zip) = ZipArchive::new(reader) else { return JarMeta::default() };
    let mut own = Vec::new();

    if let Some(m) = read_text(&mut zip, "fabric.mod.json").and_then(|t| lenient_json(&t)).and_then(|v| parse_fabric(&v)) {
        own.push(m);
    }
    if let Some(m) = read_text(&mut zip, "quilt.mod.json").and_then(|t| lenient_json(&t)).and_then(|v| parse_quilt(&v)) {
        own.push(m);
    }
    // Forge mods often write `version = "${file.jarVersion}"`; the real value is in the manifest.
    let manifest = read_text(&mut zip, "META-INF/MANIFEST.MF");
    let manifest_version = manifest.as_deref().and_then(|t| {
        t.lines().find_map(|l| l.strip_prefix("Implementation-Version:").map(|v| v.trim().to_string()))
    });
    // Signs of a modern (1.13+) Forge/NeoForge jar. Some of them (e.g. MezzConfig's standalone
    // jar, a GAMELIBRARY with its mod in jarjar) still carry an mcmod.info just for its name,
    // which must not make them look like a 1.12 mod.
    let modern = manifest.as_deref().is_some_and(|t| t.lines().any(|l| l.starts_with("FMLModType:")))
        || zip.file_names().any(|n| n.starts_with("META-INF/jarjar/"));
    if let Some(t) = read_text(&mut zip, "META-INF/neoforge.mods.toml") {
        own.extend(parse_mods_toml(&t, Kind::NeoForge, manifest_version.as_deref()));
    }
    if let Some(t) = read_text(&mut zip, "META-INF/mods.toml") {
        own.extend(parse_mods_toml(&t, Kind::Forge, manifest_version.as_deref()));
    }
    if own.is_empty() && !modern {
        if let Some(v) = read_text(&mut zip, "mcmod.info").and_then(|t| lenient_json(&t)) {
            own.extend(parse_mcmod(&v));
        }
    }

    // Bundled jars: Fabric/Quilt use META-INF/jars/, Forge/NeoForge META-INF/jarjar/.
    let mut nested = Vec::new();
    if depth < 3 {
        let names: Vec<String> = zip
            .file_names()
            .filter(|n| (n.starts_with("META-INF/jars/") || n.starts_with("META-INF/jarjar/")) && n.ends_with(".jar"))
            .map(String::from)
            .collect();
        for name in names {
            let mut bytes = Vec::new();
            let Ok(mut file) = zip.by_name(&name) else { continue };
            if file.read_to_end(&mut bytes).is_err() {
                continue;
            }
            let inner = read_jar_at(Cursor::new(bytes), depth + 1);
            nested.extend(inner.own);
            nested.extend(inner.nested);
        }
    }
    let (java, packages) = if depth == 0 { class_info(&mut zip) } else { (None, Vec::new()) };
    JarMeta { own, nested, java, packages }
}

/// Every .class file starts with 0xCAFEBABE, then minor + major version. Major 52 = Java 8,
/// 61 = Java 17, 65 = Java 21 (Java version = major - 44). We look at up to 40 classes and keep
/// the highest. Classes under META-INF/versions/ are skipped: "multi-release" jars put extra
/// copies for newer Java there that older Java simply ignores.
fn class_info<R: Read + Seek>(zip: &mut ZipArchive<R>) -> (Option<u32>, Vec<String>) {
    let names: Vec<String> = zip
        .file_names()
        .filter(|n| n.ends_with(".class") && !n.starts_with("META-INF/"))
        .map(String::from)
        .collect();
    let mut packages: Vec<String> = Vec::new();
    for n in &names {
        // Four levels deep ("net/caffeinemc/mods/sodium"): three is not enough, Sodium and
        // Lithium both start with "net/caffeinemc/mods".
        let parts: Vec<&str> = n.split('/').collect();
        if parts.len() < 2 {
            continue;
        }
        let prefix = parts[..parts.len() - 1].iter().take(4).copied().collect::<Vec<_>>().join("/");
        if !packages.iter().any(|p| *p == prefix) && packages.len() < 40 {
            packages.push(prefix);
        }
    }
    let mut java = None;
    for n in names.iter().take(40) {
        let Ok(mut file) = zip.by_name(n) else { continue };
        let mut head = [0u8; 8];
        if file.read_exact(&mut head).is_err() || head[..4] != [0xCA, 0xFE, 0xBA, 0xBE] {
            continue;
        }
        let major = u16::from_be_bytes([head[6], head[7]]) as u32;
        if (45..100).contains(&major) {
            let v = major.saturating_sub(44).max(1);
            java = Some(java.map_or(v, |j: u32| j.max(v)));
        }
    }
    (java, packages)
}

fn read_text<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<String> {
    let mut file = zip.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Some mods ship JSON with raw line breaks/tabs inside strings, which the loaders accept.
fn lenient_json(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).ok().or_else(|| {
        let cleaned: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        serde_json::from_str(&cleaned).ok()
    })
}

/// A string or a list of strings → list.
fn str_list(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

fn get_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

pub fn parse_fabric(v: &Value) -> Option<ModMeta> {
    let id = get_str(v, "id")?.to_lowercase();
    let mut deps = Vec::new();
    for (key, kind) in [("depends", DepKind::Required), ("breaks", DepKind::Breaks), ("conflicts", DepKind::Conflicts)] {
        if let Some(map) = v.get(key).and_then(Value::as_object) {
            for (dep, req) in map {
                deps.push(Dep { id: dep.to_lowercase(), kind, req: Req::Fabric(str_list(Some(req))) });
            }
        }
    }
    Some(ModMeta {
        kind: Kind::Fabric,
        name: get_str(v, "name").unwrap_or(&id).to_string(),
        version: get_str(v, "version").map(String::from),
        provides: str_list(v.get("provides")).iter().map(|p| p.to_lowercase()).collect(),
        server_only: get_str(v, "environment") == Some("server"),
        info: ModInfo {
            description: clean(get_str(v, "description")),
            authors: names(v.get("authors")),
            homepage: v.get("contact").and_then(|c| clean(get_str(c, "homepage")).or_else(|| clean(get_str(c, "sources")))),
            icon: icon_path(v.get("icon")),
        },
        deps,
        id,
    })
}

/// Quilt ids may be written as "maven.group:id".
fn quilt_id(s: &str) -> String {
    s.rsplit(':').next().unwrap_or(s).to_lowercase()
}

fn quilt_dep(entry: &Value, kind: DepKind) -> Option<Dep> {
    match entry {
        Value::String(s) => Some(Dep { id: quilt_id(s), kind, req: Req::Any }),
        Value::Object(o) => {
            let id = quilt_id(o.get("id")?.as_str()?);
            let req = match o.get("versions") {
                Some(Value::String(s)) => Req::Fabric(vec![s.clone()]),
                Some(Value::Array(_)) => Req::Fabric(str_list(o.get("versions"))),
                Some(Value::Object(m)) => match (m.get("any"), m.get("all")) {
                    (Some(any), _) => Req::Fabric(str_list(Some(any))),
                    (None, Some(all)) => Req::Fabric(vec![str_list(Some(all)).join(" ")]),
                    _ => Req::Any,
                },
                _ => Req::Any,
            };
            // "optional" or "unless <other mod>" means: not strictly needed.
            let soft = o.get("optional").and_then(Value::as_bool).unwrap_or(false) || o.contains_key("unless");
            let kind = if kind == DepKind::Required && soft { DepKind::Optional } else { kind };
            Some(Dep { id, kind, req })
        }
        _ => None, // a list of alternatives – too fuzzy to judge, skip
    }
}

pub fn parse_quilt(v: &Value) -> Option<ModMeta> {
    let ql = v.get("quilt_loader")?;
    let id = quilt_id(get_str(ql, "id")?);
    let mut deps = Vec::new();
    for (key, kind) in [("depends", DepKind::Required), ("breaks", DepKind::Breaks)] {
        for entry in ql.get(key).and_then(Value::as_array).into_iter().flatten() {
            deps.extend(quilt_dep(entry, kind));
        }
    }
    let provides = ql
        .get("provides")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str().or_else(|| get_str(p, "id")).map(quilt_id))
        .collect();
    Some(ModMeta {
        kind: Kind::Quilt,
        name: ql.get("metadata").and_then(|m| get_str(m, "name")).unwrap_or(&id).to_string(),
        version: get_str(ql, "version").map(String::from),
        provides,
        server_only: v.get("minecraft").and_then(|m| get_str(m, "environment")) == Some("dedicated_server"),
        info: ql.get("metadata").map(|m| ModInfo {
            description: clean(get_str(m, "description")),
            authors: names(m.get("contributors")),
            homepage: m.get("contact").and_then(|c| clean(get_str(c, "homepage")).or_else(|| clean(get_str(c, "sources")))),
            icon: icon_path(m.get("icon")),
        }).unwrap_or_default(),
        deps,
        id,
    })
}

pub fn parse_mods_toml(text: &str, kind: Kind, manifest_version: Option<&str>) -> Vec<ModMeta> {
    let Ok(doc) = text.parse::<toml::Table>() else { return Vec::new() };
    let all_deps = doc.get("dependencies").and_then(|d| d.as_table());
    let mut out = Vec::new();
    for m in doc.get("mods").and_then(|m| m.as_array()).into_iter().flatten() {
        let Some(raw_id) = m.get("modId").and_then(|v| v.as_str()) else { continue };
        let mut version = m.get("version").and_then(|v| v.as_str()).map(String::from);
        if version.as_deref().is_some_and(|v| v.contains("${")) {
            version = manifest_version.map(String::from);
        }
        let mut deps = Vec::new();
        for d in all_deps.and_then(|t| t.get(raw_id)).and_then(|d| d.as_array()).into_iter().flatten() {
            let Some(dep_id) = d.get("modId").and_then(|v| v.as_str()) else { continue };
            // Dependencies that only matter on a server don't affect the client.
            if d.get("side").and_then(|v| v.as_str()).is_some_and(|s| s.eq_ignore_ascii_case("server")) {
                continue;
            }
            let dep_kind = match d.get("type").and_then(|v| v.as_str()).map(str::to_lowercase).as_deref() {
                Some("required") => DepKind::Required,
                Some("optional") => DepKind::Optional,
                Some("incompatible") => DepKind::Breaks,
                Some("discouraged") => DepKind::Conflicts,
                // Old style: `mandatory = true/false`. NeoForge defaults to required.
                _ => match d.get("mandatory").and_then(|v| v.as_bool()) {
                    Some(true) => DepKind::Required,
                    Some(false) => DepKind::Optional,
                    None if kind == Kind::NeoForge => DepKind::Required,
                    None => DepKind::Optional,
                },
            };
            let req = d.get("versionRange").and_then(|v| v.as_str()).map(|s| Req::Maven(s.to_string())).unwrap_or(Req::Any);
            deps.push(Dep { id: dep_id.to_lowercase(), kind: dep_kind, req });
        }
        // A mod written in another language names its language loader at the top:
        // modLoader = "kotlinforforge" (Cobblemon). Without that mod the loader stops with
        // "Missing language kotlinforforge … wanted by …" (tested), so it is a required mod too.
        // "javafml"/"lowcodefml" come with Forge/NeoForge itself.
        if let Some(lang) = doc.get("modLoader").and_then(|v| v.as_str()).map(str::to_lowercase) {
            if !["javafml", "lowcodefml", "minecraft"].contains(&lang.as_str()) && !deps.iter().any(|d: &Dep| d.id == lang) {
                let req = doc.get("loaderVersion").and_then(|v| v.as_str()).map(|s| Req::Maven(s.to_string())).unwrap_or(Req::Any);
                deps.push(Dep { id: lang, kind: DepKind::Required, req });
            }
        }
        out.push(ModMeta {
            kind,
            id: raw_id.to_lowercase(),
            name: m.get("displayName").and_then(|v| v.as_str()).unwrap_or(raw_id).to_string(),
            version,
            deps,
            provides: Vec::new(),
            server_only: false,
            info: ModInfo {
                description: clean(m.get("description").and_then(|v| v.as_str())),
                authors: m.get("authors").and_then(|v| v.as_str()).map(|a| names(Some(&Value::String(a.into())))).unwrap_or_default(),
                homepage: clean(m.get("displayURL").and_then(|v| v.as_str())),
                icon: clean(m.get("logoFile").and_then(|v| v.as_str()).or_else(|| doc.get("logoFile").and_then(|v| v.as_str()))),
            },
        });
    }
    out
}

/// Forge 1.12 `mcmod.info`: either a list of mods or `{ "modList": [...] }`.
pub fn parse_mcmod(v: &Value) -> Vec<ModMeta> {
    let list = match v {
        Value::Array(a) => a.clone(),
        Value::Object(o) => o.get("modList").and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => Vec::new(),
    };
    list.iter()
        .filter_map(|m| {
            let id = get_str(m, "modid")?.to_lowercase();
            // "requiredMods": ["forge", "jei@[4.0,)"]
            let deps = str_list(m.get("requiredMods"))
                .iter()
                .map(|s| {
                    let (dep, range) = s.split_once('@').unwrap_or((s, ""));
                    let req = if range.is_empty() { Req::Any } else { Req::Maven(range.to_string()) };
                    Dep { id: dep.trim().to_lowercase(), kind: DepKind::Required, req }
                })
                .collect();
            Some(ModMeta {
                kind: Kind::LegacyForge,
                name: get_str(m, "name").unwrap_or(&id).to_string(),
                version: get_str(m, "version").filter(|v| !v.contains("${")).map(String::from),
                deps,
                provides: Vec::new(),
                server_only: false,
                info: ModInfo {
                    description: clean(get_str(m, "description")),
                    authors: names(m.get("authorList").or(m.get("authors"))),
                    homepage: clean(get_str(m, "url")),
                    icon: clean(get_str(m, "logoFile")),
                },
                id,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_fabric_json() {
        let v: Value = serde_json::from_str(
            r#"{"id":"Iron_Chests","name":"Iron Chests","version":"1.0","environment":"*",
                "depends":{"fabric-api":">=0.90.0","minecraft":["1.21.x"]},"breaks":{"optifabric":"*"}}"#,
        )
        .unwrap();
        let m = parse_fabric(&v).unwrap();
        assert_eq!(m.id, "iron_chests");
        assert_eq!(m.deps.len(), 3);
        assert!(m.deps.iter().any(|d| d.id == "optifabric" && d.kind == DepKind::Breaks));
    }

    #[test]
    fn parses_neoforge_toml() {
        let text = r#"
modLoader="javafml"
[[mods]]
modId="create"
version="${file.jarVersion}"
displayName="Create"
[[dependencies.create]]
modId="neoforge"
type="required"
versionRange="[21.1,)"
[[dependencies.create]]
modId="flywheel"
versionRange="[1.0,2.0)"
[[dependencies.create]]
modId="serveronly"
side="SERVER"
"#;
        let mods = parse_mods_toml(text, Kind::NeoForge, Some("6.0.1"));
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].version.as_deref(), Some("6.0.1"));
        assert_eq!(mods[0].deps.len(), 2); // server-only dependency skipped
        assert!(mods[0].deps.iter().all(|d| d.kind == DepKind::Required)); // NeoForge default
        // A Kotlin mod needs its language loader (Cobblemon).
        let kotlin = "modLoader=\"kotlinforforge\"\nloaderVersion=\"[5.10,)\"\n[[mods]]\nmodId=\"cobblemon\"\nversion=\"1.8.4\"\n";
        let mods = parse_mods_toml(kotlin, Kind::NeoForge, None);
        assert_eq!(mods[0].deps[0].id, "kotlinforforge");
        assert_eq!(mods[0].deps[0].req, Req::Maven("[5.10,)".into()));
    }

    #[test]
    fn reads_nested_jars() {
        // A jar containing fabric.mod.json and, inside META-INF/jars/, another mod jar.
        fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
            let mut buf = Cursor::new(Vec::new());
            let mut w = zip::ZipWriter::new(&mut buf);
            for (name, data) in files {
                w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
            buf.into_inner()
        }
        let inner = jar(&[("fabric.mod.json", br#"{"id":"fabric-api-base","version":"0.4.0"}"#)]);
        let outer = jar(&[
            ("fabric.mod.json", br#"{"id":"fabric-api","version":"0.141.7"}"#.as_slice()),
            ("META-INF/jars/base.jar", inner.as_slice()),
        ]);
        let meta = read_jar(Cursor::new(outer));
        assert_eq!(meta.own[0].id, "fabric-api");
        assert_eq!(meta.nested[0].id, "fabric-api-base");

        // MezzConfig standalone: GAMELIBRARY + mcmod.info for its name + the mod in jarjar.
        let info = br#"[{"modid":"mezz_config","name":"MezzConfig","version":"0.7.4","mcversion":"1.21.1"}]"#;
        let lib = jar(&[
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\nFMLModType: GAMELIBRARY\n".as_slice()),
            ("mcmod.info", info.as_slice()),
        ]);
        assert!(read_jar(Cursor::new(lib)).own.is_empty());
        // A real 1.12 mod still counts.
        let old = jar(&[("mcmod.info", info.as_slice())]);
        assert!(matches!(read_jar(Cursor::new(old)).own[0].kind, Kind::LegacyForge));
    }
}
