//! Visual config editor: turns mod config files into a list of settings (switch for
//! true/false, field for numbers and text) and writes changes back.
//!
//! Text formats (TOML, .properties, Forge .cfg, options.txt) are edited LINE BY LINE: only the
//! value on that one line is replaced, so comments, order and formatting stay exactly as the
//! mod author wrote them. JSON has no comments, so it is parsed and written back pretty-printed.

use crate::instances;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};
use tauri::AppHandle;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Toml,
    Json,
    Properties,
    ForgeCfg,
    Options,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ValueKind {
    Bool,
    Int,
    Float,
    Text,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    /// Relative to the game folder, with "/" (e.g. "config/sodium-options.json").
    pub path: String,
    pub format: Format,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// "L12" (line 12) for text formats, a JSON pointer ("/quality/weather") for JSON.
    pub id: String,
    /// Readable name incl. section, e.g. "client.renderDistance".
    pub key: String,
    pub kind: ValueKind,
    /// Value as text, without quotes.
    pub value: String,
    /// The comment lines right above the setting (mod authors explain options there).
    pub comment: Option<String>,
}

#[derive(Deserialize)]
pub struct Change {
    pub id: String,
    pub value: String,
}

fn format_of(path: &str) -> Option<Format> {
    let p = path.to_lowercase();
    if p == "options.txt" || p == "optionsof.txt" || p == "optionsshaders.txt" {
        return Some(Format::Options);
    }
    match Path::new(&p).extension()?.to_str()? {
        "toml" => Some(Format::Toml),
        "json" => Some(Format::Json),
        "properties" => Some(Format::Properties),
        "cfg" => Some(Format::ForgeCfg),
        _ => None,
    }
}

fn kind_of(raw: &str) -> ValueKind {
    if raw == "true" || raw == "false" {
        ValueKind::Bool
    } else if raw.parse::<i64>().is_ok() {
        ValueKind::Int
    } else if raw.parse::<f64>().is_ok() {
        ValueKind::Float
    } else {
        ValueKind::Text
    }
}

// ───────────────────────── text formats, line by line ─────────────────────────

/// Where the value sits in a "key = value  # comment" line: (start, end) byte range of the
/// raw value (incl. quotes) – or None if the line isn't a simple setting.
fn value_span(line: &str, sep: char) -> Option<(usize, usize)> {
    let eq = line.find(sep)?;
    let after = &line[eq + 1..];
    let start = eq + 1 + (after.len() - after.trim_start().len());
    let rest = &line[start..];
    if rest.is_empty() {
        return Some((start, start));
    }
    let len = if let Some(stripped) = rest.strip_prefix('"') {
        // Quoted: up to the closing quote (skipping \" inside).
        let mut i = 0;
        let b = stripped.as_bytes();
        while i < b.len() && !(b[i] == b'"' && (i == 0 || b[i - 1] != b'\\')) {
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        i + 2
    } else {
        rest.find(" #").or_else(|| rest.find("\t#")).unwrap_or(rest.len())
    };
    let raw = rest[..len].trim_end();
    Some((start, start + raw.len()))
}

fn unquote(raw: &str) -> (String, bool) {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        (raw[1..raw.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\"), true)
    } else {
        (raw.to_string(), false)
    }
}

/// Parses a text format into entries. Lines that aren't simple settings (arrays, tables…)
/// are left out: they stay untouched in the file.
pub fn parse_text(text: &str, format: Format) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut section: Vec<String> = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with('#') || t.starts_with('!') || t.starts_with("//") {
            comment.push(t.trim_start_matches(['#', '!', '/']).trim().to_string());
            continue;
        }
        if t.is_empty() {
            comment.clear();
            continue;
        }
        match format {
            Format::Toml if t.starts_with('[') => {
                section = vec![t.trim_matches(['[', ']']).trim().to_string()];
                comment.clear();
                continue;
            }
            Format::ForgeCfg if t.ends_with('{') => {
                section.push(t.trim_end_matches('{').trim().trim_matches('"').to_string());
                comment.clear();
                continue;
            }
            Format::ForgeCfg if t == "}" => {
                section.pop();
                continue;
            }
            _ => {}
        }
        let sep = match format {
            Format::Options => ':',
            Format::Properties if !t.contains('=') => ':',
            _ => '=',
        };
        let Some((s, e)) = value_span(line, sep) else {
            comment.clear();
            continue;
        };
        let raw = &line[s..e];
        let mut key = line[..line.find(sep).unwrap_or(0)].trim().trim_matches('"').to_string();
        let (value, quoted) = unquote(raw);
        let mut kind = if quoted { ValueKind::Text } else { kind_of(raw) };
        if format == Format::ForgeCfg {
            // "B:enabled", "I:maxCount", "D:chance", "S:name"
            if let Some((ty, name)) = key.split_once(':') {
                kind = match ty {
                    "B" => ValueKind::Bool,
                    "I" => ValueKind::Int,
                    "D" => ValueKind::Float,
                    _ => ValueKind::Text,
                };
                key = name.trim_matches('"').to_string();
            }
        }
        // Arrays / inline tables / lists can't be edited with one field: skip them.
        if !quoted && (raw.starts_with('[') || raw.starts_with('{') || raw.ends_with('<')) {
            comment.clear();
            continue;
        }
        let full = if section.is_empty() { key } else { format!("{}.{}", section.join("."), key) };
        out.push(Entry {
            id: format!("L{n}"),
            key: full,
            kind,
            value,
            comment: (!comment.is_empty()).then(|| comment.join("\n")),
        });
        comment.clear();
    }
    out
}

/// Writes new values into the given lines, keeping everything else byte for byte.
pub fn apply_text(text: &str, format: Format, changes: &[Change]) -> Result<String, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let known = parse_text(text, format);
    for c in changes {
        let entry = known.iter().find(|e| e.id == c.id).ok_or_else(|| tr!("Einstellung {} gibt es nicht mehr.", "Setting {} no longer exists.", c.id))?;
        validate(&entry.kind, &c.value, &entry.key)?;
        let n: usize = c.id[1..].parse().map_err(|_| tr!("Ungültige Zeile", "Invalid line"))?;
        let line = &lines[n];
        let sep = match format {
            Format::Options => ':',
            Format::Properties if !line.trim().contains('=') => ':',
            _ => '=',
        };
        let (s, e) = value_span(line, sep).ok_or_else(|| tr!("Zeile hat sich geändert.", "The line has changed."))?;
        let was_quoted = line[s..e].starts_with('"');
        let new_raw = if was_quoted || (format == Format::Toml && entry.kind == ValueKind::Text) {
            format!("\"{}\"", c.value.replace('\\', "\\\\").replace('"', "\\\""))
        } else {
            c.value.clone()
        };
        lines[n] = format!("{}{}{}", &line[..s], new_raw, &line[e..]);
    }
    let mut out = lines.join(newline);
    if text.ends_with('\n') {
        out.push_str(newline);
    }
    Ok(out)
}

fn validate(kind: &ValueKind, value: &str, key: &str) -> Result<(), String> {
    let ok = match kind {
        ValueKind::Bool => value == "true" || value == "false",
        ValueKind::Int => value.parse::<i64>().is_ok(),
        ValueKind::Float => value.parse::<f64>().is_ok(),
        ValueKind::Text => !value.contains('\n'),
    };
    ok.then_some(()).ok_or_else(|| tr!("„{value}“ passt nicht zu {key}.", "\"{value}\" doesn't fit {key}."))
}

// ───────────────────────── JSON ─────────────────────────

fn parse_json(v: &Value, pointer: &str, key: &str, out: &mut Vec<Entry>) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                let p = format!("{pointer}/{}", k.replace('~', "~0").replace('/', "~1"));
                let name = if key.is_empty() { k.clone() } else { format!("{key}.{k}") };
                parse_json(child, &p, &name, out);
            }
        }
        Value::Bool(b) => out.push(Entry { id: pointer.into(), key: key.into(), kind: ValueKind::Bool, value: b.to_string(), comment: None }),
        Value::Number(n) => {
            let kind = if n.is_f64() { ValueKind::Float } else { ValueKind::Int };
            out.push(Entry { id: pointer.into(), key: key.into(), kind, value: n.to_string(), comment: None })
        }
        Value::String(s) => out.push(Entry { id: pointer.into(), key: key.into(), kind: ValueKind::Text, value: s.clone(), comment: None }),
        _ => {} // arrays and null: not editable here
    }
}

fn apply_json(text: &str, changes: &[Change]) -> Result<String, String> {
    let mut root: Value = serde_json::from_str(text).map_err(|e| tr!("Die Datei ist kein gültiges JSON: {e}", "The file is not valid JSON: {e}"))?;
    for c in changes {
        let slot = root.pointer_mut(&c.id).ok_or_else(|| tr!("Einstellung {} gibt es nicht mehr.", "Setting {} no longer exists.", c.id))?;
        *slot = match slot {
            Value::Bool(_) => Value::Bool(c.value == "true"),
            Value::Number(n) if n.is_f64() => c.value.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number).ok_or_else(|| tr!("Keine gültige Kommazahl", "Not a valid decimal number"))?,
            Value::Number(_) => Value::from(c.value.parse::<i64>().map_err(|_| tr!("Keine gültige ganze Zahl", "Not a valid whole number"))?),
            _ => Value::String(c.value.clone()),
        };
    }
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ───────────────────────── commands ─────────────────────────

/// A config path from the UI must stay inside the game folder.
fn resolve(app: &AppHandle, instance_id: &str, rel: &str) -> Result<(PathBuf, Format), String> {
    let game = instances::game_dir(app, instance_id)?;
    let p = Path::new(rel);
    if p.is_absolute() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(tr!("Ungültiger Pfad.", "Invalid path."));
    }
    let format = format_of(&p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).ok_or_else(|| tr!("Dieses Dateiformat kann Kubiq nicht bearbeiten.", "Kubiq can't edit this file format."))?;
    Ok((game.join(p), format))
}

/// "de_de.json", "en_us.json", "zh_cn.toml": language files, hidden from the editor.
fn is_language_file(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    let b = stem.as_bytes();
    b.len() == 5 && b[2] == b'_' && b.iter().enumerate().all(|(i, c)| i == 2 || c.is_ascii_lowercase())
}

#[tauri::command]
pub fn list_configs(app: AppHandle, instance_id: String) -> Result<Vec<ConfigFile>, String> {
    let game = instances::game_dir(&app, &instance_id)?;
    let mut out = Vec::new();
    fn walk(base: &Path, dir: &Path, depth: u8, out: &mut Vec<ConfigFile>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if p.is_dir() && depth < 3 {
                // Translation folders (e.g. Crash Assistant ships 30 language files) are not settings.
                if !(name == "lang" || name.starts_with("locali") || name == "translations") {
                    walk(base, &p, depth + 1, out);
                }
            } else if is_language_file(&name) {
                continue;
            } else if let (Some(format), Ok(rel), Ok(meta)) = (format_of(&e.file_name().to_string_lossy()), p.strip_prefix(base), e.metadata()) {
                if meta.len() <= 1024 * 1024 && format != Format::Options {
                    out.push(ConfigFile { path: rel.to_string_lossy().replace('\\', "/"), format, size: meta.len() });
                }
            }
        }
    }
    walk(&game, &game.join("config"), 0, &mut out);
    walk(&game, &game.join("defaultconfigs"), 0, &mut out);
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    if game.join("options.txt").is_file() {
        out.insert(0, ConfigFile { path: "options.txt".into(), format: Format::Options, size: 0 });
    }
    Ok(out)
}

#[tauri::command]
pub fn read_config(app: AppHandle, instance_id: String, path: String) -> Result<Vec<Entry>, String> {
    let (file, format) = resolve(&app, &instance_id, &path)?;
    let text = std::fs::read_to_string(&file).map_err(|e| tr!("Konnte {path} nicht lesen: {e}", "Could not read {path}: {e}"))?;
    Ok(match format {
        Format::Json => {
            let v: Value = serde_json::from_str(&text).map_err(|e| tr!("{path} ist kein gültiges JSON: {e}", "{path} is not valid JSON: {e}"))?;
            let mut out = Vec::new();
            parse_json(&v, "", "", &mut out);
            out
        }
        _ => parse_text(&text, format),
    })
}

#[tauri::command]
pub fn write_config(app: AppHandle, instance_id: String, path: String, changes: Vec<Change>) -> Result<(), String> {
    let (file, format) = resolve(&app, &instance_id, &path)?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let new = match format {
        Format::Json => apply_json(&text, &changes)?,
        _ => apply_text(&text, format, &changes)?,
    };
    // Write to a temp file first: a crash mid-write can't leave a half config behind.
    let tmp = file.with_extension("kubiq-tmp");
    std::fs::write(&tmp, new).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_keeps_comments_and_formatting() {
        let text = "# General\n[client]\n\t# Show the thing\n\tshowThing = true # inline\n\tname = \"Steve\"\n\tlist = [1, 2]\n\tdistance = 12\n";
        let e = parse_text(text, Format::Toml);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].key, "client.showThing");
        assert_eq!(e[0].kind, ValueKind::Bool);
        assert_eq!(e[0].comment.as_deref(), Some("Show the thing"));
        assert_eq!(e[1].value, "Steve");
        let out = apply_text(text, Format::Toml, &[Change { id: e[0].id.clone(), value: "false".into() }, Change { id: e[1].id.clone(), value: "Alex \"A\"".into() }]).unwrap();
        assert!(out.contains("\tshowThing = false # inline\n"));
        assert!(out.contains("\tname = \"Alex \\\"A\\\"\"\n"));
        assert!(out.contains("list = [1, 2]"));
        assert!(apply_text(text, Format::Toml, &[Change { id: e[2].id.clone(), value: "viel".into() }]).is_err());
    }

    #[test]
    fn forge_cfg_and_options() {
        let cfg = "general {\n    # Enable it\n    B:enabled=true\n    I:count=5\n}\n";
        let e = parse_text(cfg, Format::ForgeCfg);
        assert_eq!(e[0].key, "general.enabled");
        assert_eq!(e[1].kind, ValueKind::Int);
        let opts = "renderDistance:12\nlang:en_us\nresourcePacks:[\"vanilla\"]\n";
        let o = parse_text(opts, Format::Options);
        assert_eq!(o.len(), 2);
        let out = apply_text(opts, Format::Options, &[Change { id: o[0].id.clone(), value: "16".into() }]).unwrap();
        assert!(out.starts_with("renderDistance:16\n"));
    }

    #[test]
    fn json_roundtrip() {
        let text = r#"{"quality":{"weather":"FANCY","fps":60,"clouds":true},"list":[1]}"#;
        let mut e = Vec::new();
        parse_json(&serde_json::from_str(text).unwrap(), "", "", &mut e);
        assert_eq!(e.len(), 3);
        let out = apply_json(text, &[Change { id: "/quality/fps".into(), value: "120".into() }]).unwrap();
        assert!(out.contains("\"fps\": 120"));
    }
}
