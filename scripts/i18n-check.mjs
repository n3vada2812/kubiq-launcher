// Lists UI texts that have no English entry in src/lib/i18n/en.ts.
// Run: node scripts/i18n-check.mjs   (exit code 1 if something is missing)
//
// Collects every t("…") key plus the values of constant tables that are translated where they
// are shown (t(x.label) etc.). Texts that are the same in English go into SAME below.
import fs from "fs";
import path from "path";
import ts from "typescript";

const SAME = new Set([
  "Kubiq", "Kubiq Client", "Kubiq {version}", "Minecraft", "Minecraft {gameVersion}", "Minecraft: Java Edition", "Minecraft-Version",
  "Mod", "Mods", "Modpacks", "Modrinth", "Configs", "Java", "Fabric", "Forge", "NeoForge", "Quilt", "Sodium", "Vulkan", "VulkanMod",
  "Log", "Log: {title}", "Server", "Shader", "Skin", "Skins", "Pack", "Packs", "Manager", "Backup", "Backups", "Snapshot", "Update",
  "Updates", "Update {version}", "Version", "Release", "Beta", "Alpha", "Hardcore", "Cheats", "Downloads", "Team", "Start", "Starts",
  "Loader", "Name", "Favorit", "Infos", "Details", "Okay", "Optional", "Neon", "Ring", "Links", "KUBIQ:…", "LIES-MICH.txt", "start.bat",
  ".mrpack", "…", " …", "1 GB", "16 GB", "1920 × 1080 (Full HD)", "2560 × 1440 (WQHD)", "{v} GB", "We love simplicity.", "Dynamic FPS",
  "{version_number} · {v} · Minecraft {v2}", "{v} · {modCount} Mods · {v2}", "{v}{v2}, Minecraft {gameVersion}{v3}", ", {modCount} Mods",
  "Mod-Loader", "Galerie", "1280 × 720", "1600 × 900", "T",
]);

const src = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, "$1")), "../src");
const files = [];
const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).forEach((e) => {
  const p = path.join(d, e.name);
  if (e.isDirectory()) walk(p);
  else if (/\.(svelte|ts)$/.test(e.name) && !p.includes("i18n")) files.push(p);
});
walk(src);

const keys = new Set();
for (const f of files) {
  const s = fs.readFileSync(f, "utf8");
  for (const m of s.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) keys.add(JSON.parse(`"${m[1]}"`));
}
// Tables whose values are passed through t() where they are shown.
const TABLES = {
  "lib/api.ts": ["STATUS_LABEL"], "lib/content.ts": ["KIND_TEXT"], "lib/crosshairs.ts": ["CROSSHAIRS"], "lib/fpsPack.ts": ["COMMON", "PACKS", "PERFORMANCE_EXTRAS"],
  "lib/components/ClientPage.svelte": ["RENDERERS", "QUALITIES", "NEWS", "MODES"], "lib/components/WorldsPanel.svelte": ["MODES"],
  "lib/components/SettingsPage.svelte": ["SIZES", "SECTIONS"], "lib/components/LaunchScreen.svelte": ["STEPS"],
  "lib/components/CrosshairEditor.svelte": ["STYLES"], "lib/components/InstancePage.svelte": ["TABS"], "lib/components/ModBrowser.svelte": ["TAB_TITLE"],
  "lib/components/FavoriteList.svelte": ["TITLES"], "lib/components/ImportCodeDialog.svelte": ["KIND_SHORT"], "lib/components/ManagerPage.svelte": ["KIND_SHORT"],
  "lib/components/ProjectView.svelte": ["SIDE", "TYPE"],
};
const SHOWN = new Set(["label", "title", "text", "why", "one", "many", "mine", "enable", "ok", "warn", "error", "unknown", "disabled",
  "survival", "creative", "adventure", "spectator", "required", "optional", "unsupported", "release", "beta", "alpha", "mod", "modpack", "resourcepack", "shader"]);
for (const [rel, names] of Object.entries(TABLES)) {
  let code = fs.readFileSync(path.join(src, rel), "utf8");
  if (rel.endsWith(".svelte")) code = code.match(/<script lang="ts">([\s\S]*?)<\/script>/)[1];
  const sf = ts.createSourceFile("x.ts", code, ts.ScriptTarget.Latest, true);
  const visit = (n, inside) => {
    if (ts.isVariableDeclaration(n) && names.includes(n.name.getText())) inside = true;
    if (inside && ts.isPropertyAssignment(n) && SHOWN.has(n.name.getText()) && !(rel.endsWith("fpsPack.ts") && n.name.getText() === "title") && ts.isStringLiteral(n.initializer) && n.initializer.text) keys.add(n.initializer.text);
    ts.forEachChild(n, (c) => visit(c, inside));
  };
  visit(sf, false);
}

const enSrc = fs.readFileSync(path.join(src, "lib/i18n/en.ts"), "utf8");
const en = new Set([...enSrc.matchAll(/^\s*("(?:[^"\\]|\\.)*"):/gm)].map((m) => JSON.parse(m[1])));
const missing = [...keys].filter((k) => !en.has(k) && !SAME.has(k)).sort();
const unused = [...en].filter((k) => !keys.has(k)).sort();
if (missing.length) console.log(`Missing English (${missing.length}):\n` + missing.map((k) => "  " + JSON.stringify(k)).join("\n"));
if (unused.length) console.log(`Unused entries (${unused.length}):\n` + unused.map((k) => "  " + JSON.stringify(k)).join("\n"));
if (!missing.length) console.log(`All ${keys.size} UI texts have English.`);
process.exit(missing.length ? 1 : 0);
