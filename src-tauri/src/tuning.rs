//! Auto-Tune: looks at the PC's parts (CPU, RAM, graphics card) and recommends the renderer
//! (Sodium/OpenGL or VulkanMod) and a quality preset, then writes matching game settings
//! (options.txt) and Java arguments (memory + ZGC). Rules only, no benchmark runs: it must be
//! instant and must not keep the PC busy.

use crate::instances;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vram_mb: u64,
    pub integrated: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu: String,
    pub threads: u32,
    pub ram_mb: u64,
    /// Best card first (dedicated before integrated, then by memory).
    pub gpus: Vec<Gpu>,
    /// vulkan-1.dll exists = a Vulkan driver is installed.
    pub vulkan: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// "low" | "mid" | "high"
    pub tier: &'static str,
    /// "sodium" | "vulkan"
    pub renderer: &'static str,
    pub renderer_reason: String,
    /// "quality" | "balanced" | "performance"
    pub quality: &'static str,
    pub quality_reason: String,
    pub memory_mb: u32,
    pub vulkan_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareReport {
    pub hardware: Hardware,
    pub recommendation: Recommendation,
}

// ───────────────────────── Detection ─────────────────────────

/// One PowerShell call (WMI + registry) instead of extra Rust crates. The registry value gives
/// the real graphics memory; WMI's AdapterRAM stops at 4 GB.
const DETECT_PS: &str = r#"
$c = Get-CimInstance Win32_Processor | Select-Object -First 1
$ram = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
$reg = Get-ItemProperty 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' -ErrorAction SilentlyContinue
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  $n = $_.Name
  $r = $reg | Where-Object { $_.DriverDesc -eq $n } | Select-Object -First 1
  $mem = if ($r -and $r.'HardwareInformation.qwMemorySize') { [uint64]$r.'HardwareInformation.qwMemorySize' } else { [uint64]$_.AdapterRAM }
  [pscustomobject]@{ name = $n; vram = $mem }
})
[pscustomobject]@{
  cpu = $c.Name; threads = $c.NumberOfLogicalProcessors; ram = [uint64]$ram; gpus = $gpus
  vulkan = Test-Path "$env:SystemRoot\System32\vulkan-1.dll"
} | ConvertTo-Json -Depth 3 -Compress
"#;

#[derive(Deserialize)]
struct RawGpu {
    name: Option<String>,
    vram: Option<u64>,
}

#[derive(Deserialize)]
struct Raw {
    cpu: Option<String>,
    threads: Option<u32>,
    ram: Option<u64>,
    gpus: Option<Vec<RawGpu>>,
    vulkan: Option<bool>,
}

/// Integrated graphics share the normal RAM and are much weaker than a graphics card.
fn is_integrated(name: &str, vram_mb: u64) -> bool {
    let n = name.to_lowercase();
    let intel_igpu = n.contains("intel") && !n.contains("arc");
    // AMD APUs: "AMD Radeon(TM) Graphics", "Radeon Vega 8", "Radeon 780M" (no "RX").
    let amd_apu = n.contains("radeon") && !n.contains(" rx") && !n.contains("pro w");
    intel_igpu || amd_apu || vram_mb < 1024
}

fn parse(json: &str) -> Option<Hardware> {
    let raw: Raw = serde_json::from_str(json).ok()?;
    let mut gpus: Vec<Gpu> = raw
        .gpus
        .unwrap_or_default()
        .into_iter()
        .filter_map(|g| {
            let name = g.name?.trim().to_string();
            // Remote desktop / virtual adapters aren't real graphics cards.
            if name.contains("Basic Display") || name.contains("Remote") || name.contains("Virtual") {
                return None;
            }
            let vram_mb = g.vram.unwrap_or(0) / (1024 * 1024);
            Some(Gpu { integrated: is_integrated(&name, vram_mb), name, vram_mb })
        })
        .collect();
    gpus.sort_by_key(|g| (g.integrated, std::cmp::Reverse(g.vram_mb)));
    Some(Hardware {
        cpu: raw.cpu.unwrap_or_default().trim().to_string(),
        threads: raw.threads.unwrap_or(4),
        ram_mb: raw.ram.unwrap_or(8 << 30) / (1024 * 1024),
        gpus,
        vulkan: raw.vulkan.unwrap_or(false),
    })
}

fn detect() -> Hardware {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", DETECT_PS])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Some(hw) = out.ok().and_then(|o| parse(&String::from_utf8_lossy(&o.stdout))) {
            return hw;
        }
    }
    // Unknown PC: assume something average.
    Hardware { cpu: String::new(), threads: 4, ram_mb: 8192, gpus: vec![], vulkan: false }
}

/// Parts don't change while Kubiq runs: detect once.
pub fn hardware() -> &'static Hardware {
    static HW: OnceLock<Hardware> = OnceLock::new();
    HW.get_or_init(detect)
}

// ───────────────────────── Rules ─────────────────────────

pub fn recommend(hw: &Hardware) -> Recommendation {
    let gpu = hw.gpus.first();
    let integrated = gpu.is_none_or(|g| g.integrated);
    let vram = gpu.map(|g| g.vram_mb).unwrap_or(0);

    let tier = if integrated || hw.threads <= 4 || hw.ram_mb < 7_500 {
        "low"
    } else if vram >= 7_500 && hw.threads >= 8 && hw.ram_mb >= 15_000 {
        "high"
    } else {
        "mid"
    };

    let gpu_name = gpu.map(|g| g.name.as_str()).unwrap_or(crate::i18n::pick("deine Grafik", "your graphics"));
    // Owner's choice (2026-12-09): VulkanMod is the recommendation on every card that has a
    // Vulkan driver; Sodium stays available for shaders (Iris) and mods VulkanMod can't run.
    let (renderer, renderer_reason) = if !hw.vulkan {
        ("sodium", tr!("Auf diesem PC ist kein Vulkan-Treiber installiert, darum OpenGL mit Sodium.", "This PC has no Vulkan driver installed, so OpenGL with Sodium."))
    } else {
        (
            "vulkan",
            tr!("{gpu_name} unterstützt Vulkan: VulkanMod holt damit die meisten FPS heraus. Nimm Sodium, wenn du Shader oder sehr viele Mods willst.", "{gpu_name} supports Vulkan: VulkanMod gets the most FPS out of it. Take Sodium if you want shaders or lots of mods."),
        )
    };

    let (quality, quality_reason) = match tier {
        "low" => ("performance", tr!("Dein PC ist eher schwach: Maximale Leistung holt die meisten FPS heraus.", "Your PC is on the weaker side: Maximum performance gets the most FPS out of it.")),
        "high" => ("quality", tr!("Dein PC ist stark genug für hohe Sichtweite und schöne Grafik, ohne dass die FPS leiden.", "Your PC is strong enough for a high render distance and nice graphics without the FPS suffering.")),
        _ => ("balanced", tr!("Dein PC liegt in der Mitte: Ausgewogen gibt gute Grafik und flüssige FPS.", "Your PC is in the middle: Balanced gives good graphics and smooth FPS.")),
    };

    // More memory isn't faster: Minecraft with these mods needs 2–4 GB; the rest stays free
    // for Windows and the graphics driver.
    let memory_mb = if hw.ram_mb < 7_500 {
        2048
    } else if hw.ram_mb < 15_000 {
        3072
    } else {
        4096
    };

    Recommendation {
        tier,
        renderer,
        renderer_reason,
        quality,
        quality_reason: quality_reason.to_string(),
        memory_mb,
        vulkan_available: hw.vulkan,
    }
}

/// options.txt values for a quality preset on a hardware tier.
fn preset(quality: &str, tier: &str) -> Vec<(&'static str, String)> {
    if quality == "performance" {
        return performance_preset();
    }
    let pick = |low: u32, mid: u32, high: u32| match tier {
        "low" => low,
        "high" => high,
        _ => mid,
    };
    let (rd, sim) = match quality {
        "performance" => (pick(6, 8, 12), pick(5, 6, 8)),
        "quality" => (pick(10, 16, 24), pick(8, 10, 12)),
        _ => (pick(8, 12, 16), pick(6, 8, 10)),
    };
    let fast = quality == "performance";
    let s = |v: &str| v.to_string();
    vec![
        ("renderDistance", rd.to_string()),
        ("simulationDistance", sim.to_string()),
        ("graphicsPreset", s(if fast { "\"fast\"" } else { "\"fancy\"" })),
        ("renderClouds", s(match quality { "performance" => "\"false\"", "quality" => "\"true\"", _ => "\"fast\"" })),
        ("particles", s(if fast { "1" } else { "0" })), // 0 = all, 1 = decreased
        ("entityShadows", s(if fast { "false" } else { "true" })),
        ("biomeBlendRadius", s(match quality { "performance" => "0", "quality" => "3", _ => "2" })),
        ("cutoutLeaves", s(if fast { "false" } else { "true" })),
        ("chunkSectionFadeInTime", s(if fast { "0.0" } else { "0.75" })),
        ("enableVsync", s("false")),
        ("maxFps", s("260")), // 260 = unlimited
        // Vanilla drops to 30 FPS when it thinks you are AFK; only throttle when minimized.
        ("inactivityFpsLimit", s("\"minimized\"")),
        // Straight to the title screen: no accessibility onboarding, multiplayer warning or
        // tutorial pop-ups on the first start.
        ("onboardAccessibility", s("false")),
        ("skipMultiplayerWarning", s("true")),
        ("tutorialStep", s("none")),
    ]
}

/// "Maximale Leistung": the owner's own tuned settings (taken from their game on 2026-12-10),
/// the same on every PC: everything that costs FPS is off or minimal.
fn performance_preset() -> Vec<(&'static str, String)> {
    [
        ("renderDistance", "2"),
        ("simulationDistance", "5"),
        ("graphicsPreset", "\"custom\""),
        ("renderClouds", "\"fast\""),
        ("cloudRange", "2"),
        ("particles", "2"), // 2 = minimal
        ("entityShadows", "false"),
        ("entityDistanceScaling", "0.5"),
        ("ao", "false"),
        ("biomeBlendRadius", "1"),
        ("cutoutLeaves", "false"),
        ("improvedTransparency", "false"),
        ("mipmapLevels", "2"),
        ("maxAnisotropyBit", "1"),
        ("textureFiltering", "0"),
        ("weatherRadius", "3"),
        ("vignette", "false"),
        ("menuBackgroundBlurriness", "2"),
        ("prioritizeChunkUpdates", "0"),
        ("chunkSectionFadeInTime", "0.0"),
        ("fullscreen", "true"),
        ("enableVsync", "false"),
        ("maxFps", "260"),
        ("inactivityFpsLimit", "\"minimized\""),
        ("onboardAccessibility", "false"),
        ("skipMultiplayerWarning", "true"),
        ("tutorialStep", "none"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .collect()
}

/// VulkanMod keeps its own video settings in config/vulkanmod_settings.json. For "Maximale
/// Leistung" we set the owner's values there too. Only an existing file is changed (VulkanMod
/// writes it on its first start; a half file could miss values it needs, like the video mode).
fn patch_vulkanmod(config_dir: &std::path::Path, quality: &str) -> Result<bool, String> {
    let file = config_dir.join("vulkanmod_settings.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(false) };
    let mut json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let Some(obj) = json.as_object_mut() else { return Ok(false) };
    let fast = quality == "performance";
    obj.insert("advCulling".into(), (if fast { 1 } else { 2 }).into());
    obj.insert("ambientOcclusion".into(), (if fast { 0 } else { 1 }).into());
    obj.insert("textureAnimations".into(), (!fast).into());
    obj.insert("entityCulling".into(), true.into());
    obj.insert("indirectDraw".into(), true.into());
    obj.insert("uniqueOpaqueLayer".into(), true.into());
    obj.insert("backFaceCulling".into(), true.into());
    obj.insert("frameQueueSize".into(), 2.into());
    std::fs::write(&file, serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Replaces (or adds) `key:value` lines, keeping everything else the player set.
pub fn patch_options(existing: &str, values: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    for (key, value) in values {
        let prefix = format!("{key}:");
        match lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            Some(line) => *line = format!("{key}:{value}"),
            None => lines.push(format!("{key}:{value}")),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

// ───────────────────────── Commands ─────────────────────────

#[tauri::command]
pub async fn detect_hardware() -> Result<HardwareReport, String> {
    tokio::task::spawn_blocking(|| {
        let hardware = hardware().clone();
        let recommendation = recommend(&hardware);
        HardwareReport { hardware, recommendation }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Writes the preset into the instance's options.txt and sets memory + ZGC.
/// Returns short German lines of what was set, so the UI can show them.
#[tauri::command]
pub async fn apply_tuning(app: AppHandle, instance_id: String, quality: String) -> Result<Vec<String>, String> {
    if !["quality", "balanced", "performance"].contains(&quality.as_str()) {
        return Err(tr!("Unbekannte Einstellung.", "Unknown setting."));
    }
    crate::mods::ensure_not_running(&app, &instance_id)?;
    let mut instance = instances::load(&app, &instance_id)?;
    let rec = tokio::task::spawn_blocking(|| recommend(hardware())).await.map_err(|e| e.to_string())?;

    let file = crate::paths::instances_dir(&app)?.join(&instance.id).join("minecraft").join("options.txt");
    let existing = std::fs::read_to_string(&file).unwrap_or_default();
    let values = preset(&quality, rec.tier);
    std::fs::write(&file, patch_options(&existing, &values)).map_err(|e| e.to_string())?;
    let vulkan = patch_vulkanmod(&file.with_file_name("config"), &quality)?;

    instance.memory_mb = Some(rec.memory_mb);
    instance.jvm_args = Some(crate::jvmargs::FAST_GC.to_string());
    instances::save(&app, &instance)?;
    let mut lines = summary(&values, rec.memory_mb);
    if vulkan {
        lines.push(if quality == "performance" { tr!("VulkanMod: Culling, kein AO, keine Texturanimationen", "VulkanMod: culling, no AO, no texture animations") } else { tr!("VulkanMod-Einstellungen angepasst", "VulkanMod settings adjusted") });
    }
    Ok(lines)
}

fn summary(values: &[(&str, String)], memory_mb: u32) -> Vec<String> {
    let get = |k: &str| values.iter().find(|(key, _)| *key == k).map(|(_, v)| v.trim_matches('"').to_string()).unwrap_or_default();
    vec![
        tr!("Sichtweite {} Chunks, Simulation {}", "Render distance {} chunks, simulation {}", get("renderDistance"), get("simulationDistance")),
        tr!("VSync aus, FPS unbegrenzt, keine AFK-Drosselung", "VSync off, FPS unlimited, no AFK throttling"),
        match get("graphicsPreset").as_str() { "fancy" => tr!("Grafik Schön", "Graphics fancy"), _ => tr!("Grafik Schnell", "Graphics fast") },
        tr!("Arbeitsspeicher {} GB, ZGC (weniger Ruckler)", "Memory {} GB, ZGC (fewer stutters)", memory_mb / 1024),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(threads: u32, ram_gb: u64, gpu: &str, vram_gb: u64) -> Hardware {
        let vram_mb = vram_gb * 1024;
        Hardware {
            cpu: "test".into(),
            threads,
            ram_mb: ram_gb * 1024,
            gpus: vec![Gpu { name: gpu.into(), vram_mb, integrated: is_integrated(gpu, vram_mb) }],
            vulkan: true,
        }
    }

    #[test]
    fn performance_is_the_owners_preset_on_every_pc() {
        for tier in ["low", "mid", "high"] {
            let p = preset("performance", tier);
            let get = |k: &str| p.iter().find(|(key, _)| *key == k).map(|(_, v)| v.clone());
            assert_eq!(get("renderDistance").as_deref(), Some("2"));
            assert_eq!(get("ao").as_deref(), Some("false"));
        }
        let dir = std::env::temp_dir().join("kubiq-vk-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vulkanmod_settings.json"), r#"{"videoMode":{"width":1},"advCulling":2,"textureAnimations":true}"#).unwrap();
        assert!(patch_vulkanmod(&dir, "performance").unwrap());
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("vulkanmod_settings.json")).unwrap()).unwrap();
        assert_eq!(v["advCulling"], 1);
        assert_eq!(v["textureAnimations"], false);
        assert_eq!(v["videoMode"]["width"], 1); // own monitor values stay
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tiers_and_renderers() {
        let strong = recommend(&hw(12, 32, "AMD Radeon RX 7900 XT", 20));
        assert_eq!((strong.tier, strong.renderer, strong.quality, strong.memory_mb), ("high", "vulkan", "quality", 4096));

        let laptop = recommend(&hw(8, 8, "Intel(R) UHD Graphics 620", 1));
        assert_eq!((laptop.tier, laptop.renderer, laptop.quality), ("low", "vulkan", "performance"));

        let apu = recommend(&hw(12, 16, "AMD Radeon(TM) Graphics", 2));
        assert_eq!(apu.tier, "low");

        let mid = recommend(&hw(8, 16, "NVIDIA GeForce GTX 1650", 4));
        assert_eq!((mid.tier, mid.renderer, mid.quality), ("mid", "vulkan", "balanced"));
    }

    #[test]
    fn no_vulkan_means_sodium() {
        let mut h = hw(8, 8, "Intel(R) HD Graphics 4000", 1);
        h.vulkan = false;
        assert_eq!(recommend(&h).renderer, "sodium");
    }

    #[test]
    fn parses_powershell_output() {
        let json = r#"{"cpu":"12th Gen Intel(R) Core(TM) i5-12400F","threads":12,"ram":34359738368,"gpus":[{"name":"Microsoft Basic Display Adapter","vram":0},{"name":"AMD Radeon RX 7900 XT","vram":21458059264}],"vulkan":true}"#;
        let h = parse(json).unwrap();
        assert_eq!(h.gpus.len(), 1);
        assert_eq!(h.gpus[0].vram_mb, 20464);
        assert!(!h.gpus[0].integrated);
        assert_eq!(h.ram_mb, 32768);
    }

    #[test]
    fn patches_options_keeping_the_rest() {
        let out = patch_options("fov:0.5\nrenderDistance:16\n", &[("renderDistance", "8".into()), ("particles", "1".into())]);
        assert_eq!(out, "fov:0.5\nrenderDistance:8\nparticles:1\n");
    }
}
