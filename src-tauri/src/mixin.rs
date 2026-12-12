//! Mixin conflicts: two mods that each *replace* the same Minecraft method.
//!
//! Mods change Minecraft with "mixins". Most of them only add a few lines (@Inject), and many
//! mods can do that to the same method without trouble. `@Overwrite` is different: it swaps the
//! whole method for the mod's own version. If two mods overwrite the same method, only one of
//! them can win, and the other mod silently doesn't work (or the game crashes at start).
//!
//! How: read the mod's mixin configs (named in fabric.mod.json, quilt.mod.json, mods.toml or
//! the jar manifest), open every mixin class listed there and read the class file directly:
//! the `@Mixin` annotation says which Minecraft class it targets, `@Overwrite` on a method says
//! which method it replaces. No Java needed, just the class file format.
//! Mixin configs with a "plugin" are skipped (see overwrites()). Not covered: mixins in nested jars (jar-in-jar) and @Redirect/@ModifyConstant overlaps,
//! which can also clash but are much more often harmless.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use zip::ZipArchive;

/// One method a mod replaces: (target class with slashes, method name + descriptor).
pub type Overwrite = (String, String);

const MIXIN: &str = "Lorg/spongepowered/asm/mixin/Mixin;";
const OVERWRITE: &str = "Lorg/spongepowered/asm/mixin/Overwrite;";

/// All @Overwrite targets of one mod jar. Broken or unusual files just give fewer results.
pub fn overwrites<R: Read + Seek>(reader: R) -> Vec<Overwrite> {
    let Ok(mut zip) = ZipArchive::new(reader) else { return Vec::new() };
    let mut out = BTreeSet::new();
    for config in mixin_configs(&mut zip) {
        let Some(text) = read_text(&mut zip, &config) else { continue };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        // A config with a "plugin" decides at game start which mixins really apply, and mods
        // use exactly that to step aside for each other (Lithium does it for FerriteCore, for
        // example). We can't run that code, so we stay quiet about those instead of warning
        // about pairs that work fine.
        if json.get("plugin").is_some_and(|p| p.is_string()) {
            continue;
        }
        let package = json["package"].as_str().unwrap_or("").replace('.', "/");
        for list in ["mixins", "client", "server"] {
            for name in json[list].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                let path = if package.is_empty() { format!("{}.class", name.replace('.', "/")) } else { format!("{package}/{}.class", name.replace('.', "/")) };
                let Some(bytes) = read_bytes(&mut zip, &path) else { continue };
                if let Some(class) = parse_class(&bytes) {
                    for target in &class.targets {
                        for m in &class.overwrites {
                            out.insert((target.clone(), m.clone()));
                        }
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}

/// True when the jar has mixins and every one of them is listed only under "client": the mod
/// changes nothing that a server runs. A good hint for client-only mods whose authors forgot
/// to mark them (server generator). Mods without mixins give false.
pub fn only_client_mixins<R: Read + Seek>(reader: R) -> bool {
    let Ok(mut zip) = ZipArchive::new(reader) else { return false };
    let mut client = 0;
    for config in mixin_configs(&mut zip) {
        let Some(json) = read_text(&mut zip, &config).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        let count = |k: &str| json[k].as_array().map_or(0, |a| a.len());
        if count("mixins") > 0 || count("server") > 0 {
            return false;
        }
        client += count("client");
    }
    client > 0
}

/// Names of the mixin config files a jar declares.
fn mixin_configs<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(v) = read_text(zip, "fabric.mod.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        for m in v["mixins"].as_array().into_iter().flatten() {
            if let Some(s) = m.as_str().or_else(|| m["config"].as_str()) {
                out.push(s.to_string());
            }
        }
    }
    if let Some(v) = read_text(zip, "quilt.mod.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        match &v["mixin"] {
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(a) => out.extend(a.iter().filter_map(|x| x.as_str().map(String::from))),
            _ => {}
        }
    }
    // Forge/NeoForge: [[mixins]] config="x.mixins.json" in the toml.
    for toml in ["META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        for line in read_text(zip, toml).unwrap_or_default().lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("config") {
                if let Some(v) = rest.trim_start().strip_prefix('=') {
                    out.push(v.trim().trim_matches('"').trim_matches('\'').to_string());
                }
            }
        }
    }
    // Older Forge mods name them in the manifest.
    for line in read_text(zip, "META-INF/MANIFEST.MF").unwrap_or_default().lines() {
        if let Some(list) = line.strip_prefix("MixinConfigs:") {
            out.extend(list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        }
    }
    out.sort();
    out.dedup();
    out
}

fn read_bytes<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let mut f = zip.by_name(name).ok()?;
    if f.size() > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn read_text<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<String> {
    read_bytes(zip, name).map(|b| String::from_utf8_lossy(&b).into_owned())
}

// ───────────────────────── class file reading ─────────────────────────

#[derive(Default, Debug, PartialEq)]
pub struct MixinClass {
    /// Target classes from @Mixin (value = class literals, targets = strings), with slashes.
    pub targets: Vec<String>,
    /// Methods marked @Overwrite: "name(descriptor)".
    pub overwrites: Vec<String>,
}

struct Cursor<'a> {
    b: &'a [u8],
    p: usize,
}

impl Cursor<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from(self.u8()?) << 8 | u16::from(self.u8()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from(self.u16()?) << 16 | u32::from(self.u16()?))
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        if self.p + n > self.b.len() {
            return None;
        }
        self.p += n;
        Some(())
    }
}

/// Reads only what we need from a .class file: the constant pool (strings), the class
/// annotations and each method's name, descriptor and annotations.
pub fn parse_class(bytes: &[u8]) -> Option<MixinClass> {
    let mut c = Cursor { b: bytes, p: 0 };
    if c.u32()? != 0xCAFE_BABE {
        return None;
    }
    c.skip(4)?; // version
    let count = c.u16()? as usize;
    // Index → UTF-8 text (all we need: names, descriptors, annotation strings).
    let mut utf8: Vec<Option<String>> = vec![None; count];
    let mut i = 1;
    while i < count {
        match c.u8()? {
            1 => {
                let len = c.u16()? as usize;
                let start = c.p;
                c.skip(len)?;
                utf8[i] = Some(String::from_utf8_lossy(&bytes[start..start + len]).into_owned());
            }
            7 | 8 | 16 | 19 | 20 => c.skip(2)?,
            15 => c.skip(3)?,
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => c.skip(4)?,
            5 | 6 => {
                c.skip(8)?;
                i += 1; // longs and doubles take two slots
            }
            _ => return None,
        }
        i += 1;
    }
    let text = |idx: u16| utf8.get(idx as usize).and_then(|s| s.clone());

    c.skip(6)?; // access, this, super
    let interfaces = c.u16()? as usize;
    c.skip(interfaces * 2)?;

    let mut out = MixinClass::default();
    // Fields: skipped (name, descriptor, attributes).
    for _ in 0..c.u16()? {
        c.skip(6)?;
        skip_attributes(&mut c)?;
    }
    for _ in 0..c.u16()? {
        c.skip(2)?;
        let name = text(c.u16()?)?;
        let desc = text(c.u16()?)?;
        let mut is_overwrite = false;
        for _ in 0..c.u16()? {
            let attr = text(c.u16()?)?;
            let len = c.u32()? as usize;
            let end = c.p + len;
            if attr.starts_with("Runtime") && attr.ends_with("Annotations") && !attr.contains("Parameter") && !attr.contains("Type") {
                let anns = read_annotations(&mut c, &text)?;
                is_overwrite |= anns.iter().any(|a| a.0 == OVERWRITE);
            }
            c.p = end;
        }
        if is_overwrite {
            out.overwrites.push(format!("{name}{desc}"));
        }
    }
    for _ in 0..c.u16()? {
        let attr = text(c.u16()?)?;
        let len = c.u32()? as usize;
        let end = c.p + len;
        if attr.starts_with("Runtime") && attr.ends_with("Annotations") && !attr.contains("Parameter") && !attr.contains("Type") {
            for (ty, values) in read_annotations(&mut c, &text)? {
                if ty == MIXIN {
                    for v in values {
                        let v = v.strip_prefix('L').and_then(|s| s.strip_suffix(';')).map(String::from).unwrap_or(v);
                        out.targets.push(v.replace('.', "/"));
                    }
                }
            }
        }
        c.p = end;
    }
    Some(out)
}

fn skip_attributes(c: &mut Cursor) -> Option<()> {
    for _ in 0..c.u16()? {
        c.skip(2)?;
        let len = c.u32()? as usize;
        c.skip(len)?;
    }
    Some(())
}

/// (annotation type, string/class values of its "value" and "targets" elements)
fn read_annotations(c: &mut Cursor, text: &dyn Fn(u16) -> Option<String>) -> Option<Vec<(String, Vec<String>)>> {
    let mut out = Vec::new();
    for _ in 0..c.u16()? {
        out.push(read_annotation(c, text, 0)?);
    }
    Some(out)
}

fn read_annotation(c: &mut Cursor, text: &dyn Fn(u16) -> Option<String>, depth: u8) -> Option<(String, Vec<String>)> {
    if depth > 8 {
        return None;
    }
    let ty = text(c.u16()?)?;
    let mut values = Vec::new();
    for _ in 0..c.u16()? {
        let name = text(c.u16()?)?;
        let keep = name == "value" || name == "targets";
        read_element(c, text, depth, if keep { Some(&mut values) } else { None })?;
    }
    Some((ty, values))
}

fn read_element(c: &mut Cursor, text: &dyn Fn(u16) -> Option<String>, depth: u8, mut keep: Option<&mut Vec<String>>) -> Option<()> {
    match c.u8()? {
        b's' | b'c' => {
            let v = text(c.u16()?)?;
            if let Some(k) = keep {
                k.push(v);
            }
        }
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => c.skip(2)?,
        b'e' => c.skip(4)?,
        b'@' => {
            read_annotation(c, text, depth + 1)?;
        }
        b'[' => {
            for _ in 0..c.u16()? {
                read_element(c, text, depth + 1, keep.as_deref_mut())?;
            }
        }
        _ => return None,
    }
    Some(())
}

// ───────────────────────── comparing mods ─────────────────────────

/// Methods overwritten by more than one mod: (file A, file B, "Class.method").
pub fn conflicts(mods: &[(String, Vec<Overwrite>)]) -> Vec<(String, String, String)> {
    let mut by_target: BTreeMap<&Overwrite, Vec<&str>> = BTreeMap::new();
    for (file, list) in mods {
        for o in list {
            let files = by_target.entry(o).or_default();
            if !files.contains(&file.as_str()) {
                files.push(file);
            }
        }
    }
    let mut out = Vec::new();
    for ((class, method), files) in by_target {
        for (i, a) in files.iter().enumerate() {
            for b in &files[i + 1..] {
                let short_class = class.rsplit('/').next().unwrap_or(class);
                let short_method = method.split('(').next().unwrap_or(method);
                out.push((a.to_string(), b.to_string(), format!("{short_class}.{short_method}")));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a tiny class file: @Mixin(targets = "net.minecraft.Foo") with one @Overwrite
    /// method "tick()V" and one plain method.
    fn class_bytes() -> Vec<u8> {
        let mut pool: Vec<Vec<u8>> = Vec::new();
        let utf = |s: &str| {
            let mut v = vec![1u8];
            v.extend((s.len() as u16).to_be_bytes());
            v.extend(s.as_bytes());
            v
        };
        // 1..=10
        for s in ["Test", "java/lang/Object", MIXIN, "targets", "net.minecraft.Foo", OVERWRITE, "tick", "()V", "RuntimeInvisibleAnnotations", "other"] {
            pool.push(utf(s));
        }
        pool.push(vec![7, 0, 1]); // 11 class Test
        pool.push(vec![7, 0, 2]); // 12 class Object
        let mut b = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 65];
        b.extend(((pool.len() + 1) as u16).to_be_bytes());
        for p in pool {
            b.extend(p);
        }
        b.extend([0, 1, 0, 11, 0, 12, 0, 0]); // access, this, super, 0 interfaces
        b.extend([0, 0]); // 0 fields
        b.extend([0, 2]); // 2 methods
        // tick()V with @Overwrite
        b.extend([0, 1, 0, 7, 0, 8, 0, 1, 0, 9]);
        let ann = [0u8, 1, 0, 6, 0, 0];
        b.extend((ann.len() as u32).to_be_bytes());
        b.extend(ann);
        // other()V without annotations
        b.extend([0, 1, 0, 10, 0, 8, 0, 0]);
        // class attribute: @Mixin(targets = {"net.minecraft.Foo"})
        b.extend([0, 1, 0, 9]);
        let ann = [0u8, 1, 0, 3, 0, 1, 0, 4, b'[', 0, 1, b's', 0, 5];
        b.extend((ann.len() as u32).to_be_bytes());
        b.extend(ann);
        b
    }

    #[test]
    fn reads_mixin_class() {
        let c = parse_class(&class_bytes()).expect("parses");
        assert_eq!(c.targets, vec!["net/minecraft/Foo".to_string()]);
        assert_eq!(c.overwrites, vec!["tick()V".to_string()]);
        assert!(parse_class(b"not a class").is_none());
    }

    #[test]
    fn finds_double_overwrite() {
        let o = ("net/minecraft/Foo".to_string(), "tick()V".to_string());
        let other = ("net/minecraft/Bar".to_string(), "x()V".to_string());
        let mods = vec![("a.jar".to_string(), vec![o.clone()]), ("b.jar".to_string(), vec![o, other]), ("c.jar".to_string(), vec![])];
        let found = conflicts(&mods);
        assert_eq!(found, vec![("a.jar".into(), "b.jar".into(), "Foo.tick".into())]);
    }
}

/// Manual check on real jars: `cargo test real_jars -- --ignored --nocapture` with
/// KUBIQ_MIXIN_JARS = folder of .jar files (nested META-INF/jars are opened too).
#[cfg(test)]
mod real_tests {
    use super::*;
    use std::io::Cursor;

    fn walk(name: &str, bytes: Vec<u8>, out: &mut Vec<(String, Vec<Overwrite>)>, stats: &mut (usize, usize)) {
        let list = overwrites(Cursor::new(bytes.clone()));
        let Ok(mut zip) = ZipArchive::new(Cursor::new(bytes)) else { return };
        // How many listed mixin classes could be read at all.
        for config in mixin_configs(&mut zip) {
            let Some(text) = read_text(&mut zip, &config) else { continue };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
            let package = json["package"].as_str().unwrap_or("").replace('.', "/");
            for l in ["mixins", "client", "server"] {
                for n in json[l].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                    let path = format!("{package}/{}.class", n.replace('.', "/"));
                    if let Some(b) = read_bytes(&mut zip, &path) {
                        stats.0 += 1;
                        if parse_class(&b).is_some_and(|c| !c.targets.is_empty()) {
                            stats.1 += 1;
                        }
                    }
                }
            }
        }
        println!("{name}: {} overwrites", list.len());
        out.push((name.to_string(), list));
        let nested: Vec<String> = zip.file_names().filter(|n| n.starts_with("META-INF/jars/") && n.ends_with(".jar")).map(String::from).collect();
        for n in nested {
            if let Some(b) = read_bytes(&mut zip, &n) {
                walk(&n, b, out, stats);
            }
        }
    }

    #[test]
    #[ignore]
    fn real_jars() {
        let dir = std::env::var("KUBIQ_MIXIN_JARS").expect("set KUBIQ_MIXIN_JARS");
        let mut out = Vec::new();
        let mut stats = (0, 0);
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().extension().is_some_and(|x| x == "jar") {
                walk(&e.file_name().to_string_lossy(), std::fs::read(e.path()).unwrap(), &mut out, &mut stats);
            }
        }
        println!("mixin classes read: {} of {} have a @Mixin target", stats.1, stats.0);
        println!("conflicts: {:?}", conflicts(&out));
        assert!(stats.0 == 0 || stats.1 * 10 >= stats.0 * 9, "parser misses too many classes");
    }
}
