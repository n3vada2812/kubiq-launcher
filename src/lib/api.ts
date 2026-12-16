import { t, locale } from "$lib/i18n.svelte";
// Typed wrappers around the Rust commands in src-tauri/src.
// The UI only talks to Rust through these functions.

import { invoke } from "@tauri-apps/api/core";

export type Loader = "vanilla" | "fabric" | "forge" | "neoforge" | "quilt";

export const LOADERS: { id: Loader; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "fabric", label: "Fabric" },
  { id: "forge", label: "Forge" },
  { id: "neoforge", label: "NeoForge" },
  { id: "quilt", label: "Quilt" },
];

export interface GameVersion {
  id: string;
  kind: "release" | "snapshot" | "old_beta" | "old_alpha";
  releaseTime: string;
}

export interface Instance {
  id: string;
  name: string;
  gameVersion: string;
  loader: Loader;
  /** e.g. "0.16.9" (Fabric) or "1.20.1-47.3.0" (Forge). null = vanilla / pick at first launch. */
  loaderVersion: string | null;
  createdAt: number;
  lastPlayed: number | null;
  /** Total play time in seconds. */
  playtimeSecs: number;
  /** Switched-on mods, counted when the list is loaded. */
  modCount: number;
  /** Verdict of the last mod check (saved by checkMods). null = never checked. */
  lastCheck: { errors: number; warnings: number } | null;
  /** The instance has its own cover picture (load it with getInstanceCover). */
  hasCover: boolean;
  /** Own Java arguments, e.g. ZGC for FPS instances. */
  jvmArgs?: string;
  /** Own RAM in MB; missing = the value from the settings. */
  memoryMb?: number;
  /** Run by Kubiq itself (the Kubiq Client): hidden in the library. */
  managed: boolean;
  /** Library folder ("Mit Freunden" …), if any. */
  group?: string;
}

/** Own cover picture as a data URL, or null. */
export const getInstanceCover = (id: string) => invoke<string | null>("get_instance_cover", { id });
/** Opens a file dialog; the picked picture (PNG/JPG/WebP, max 8 MB) becomes the cover. false = cancelled. */
export const pickInstanceCover = (id: string) => invoke<boolean>("pick_instance_cover", { id });
/** Back to the generated block island. */
export const removeInstanceCover = (id: string) => invoke<void>("remove_instance_cover", { id });

export interface LoaderVersion {
  id: string;
  label: string;
  recommended: boolean;
}

export const listGameVersions = () => invoke<GameVersion[]>("list_game_versions");

export const listLoaderVersions = (loader: Loader, gameVersion: string) =>
  invoke<LoaderVersion[]>("list_loader_versions", { loader, gameVersion });

export const listInstances = () => invoke<Instance[]>("list_instances");

export const createInstance = (name: string, gameVersion: string, loader: Loader, loaderVersion: string | null) =>
  invoke<Instance>("create_instance", { new: { name, gameVersion, loader, loaderVersion } });

/** Short loader version for display: Forge's "1.20.1-47.3.0" → "47.3.0". */
export const shortLoaderVersion = (i: Instance) =>
  i.loaderVersion?.startsWith(i.gameVersion + "-") ? i.loaderVersion.slice(i.gameVersion.length + 1) : i.loaderVersion;

export const deleteInstance = (id: string) => invoke<void>("delete_instance", { id });

/** Switches the instance to the newest recommended loader version. */
export const updateLoaderVersion = (id: string) => invoke<Instance>("update_loader_version", { id });

export const openInstanceFolder = (id: string) => invoke<void>("open_instance_folder", { id });

// ── Mods (Modrinth) ──

export interface SearchHit {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  icon_url: string | null;
  author: string;
  downloads: number;
  display_categories: string[];
  /** Project color from Modrinth (0xRRGGBB), used to tint the card. */
  color: number | null;
  /** Title picture from the gallery, if the project has one. */
  featured_gallery: string | null;
}

export interface SearchResult {
  hits: SearchHit[];
  total_hits: number;
}

export type ModSort = "relevance" | "downloads" | "updated" | "newest";

/** loader / gameVersion null = no filter (Entdecken without a target instance). */
export const searchMods = (query: string, loader: Loader | null, gameVersion: string | null, sort: ModSort, offset: number) =>
  invoke<SearchResult>("search_mods", { query, loader, gameVersion, sort, offset });

export interface ModEntry {
  fileName: string;
  title: string;
  projectId: string | null;
  versionId: string | null;
  versionNumber: string | null;
  iconUrl: string | null;
  sha1: string | null;
  /** Installed automatically because another mod needs it. */
  dependency: boolean;
}

export interface InstalledMod extends ModEntry {
  enabled: boolean;
}

export const listInstalledMods = (instanceId: string) => invoke<InstalledMod[]>("list_installed_mods", { instanceId });

/** versionId = one exact version the player picked; without it Kubiq takes the newest that fits. */
/**
 * Installs a Modrinth mod (+ required dependencies). Rust tries it first on a copy of the mod
 * list; if that would add new errors (e.g. a library version another mod can't take) it
 * refuses with KUBIQ_CONFLICT, and the player is asked here whether to install anyway.
 * Every caller gets this question, so no install can quietly break a working instance.
 */
export async function installMod(instanceId: string, projectId: string, versionId?: string): Promise<ModEntry[]> {
  const args = { instanceId, projectId, versionId: versionId ?? null };
  try {
    return await invoke<ModEntry[]>("install_mod", { ...args, force: false });
  } catch (e) {
    const msg = String(e);
    if (!msg.startsWith("KUBIQ_CONFLICT\n")) throw e;
    const { ask } = await import("$lib/ask.svelte");
    const { t } = await import("$lib/i18n.svelte");
    const ok = await ask({
      title: t("Achtung, das macht was kaputt"),
      text: t("Kubiq hat die Installation vorher ausprobiert. Danach gäbe es diese neuen Fehler:"),
      items: msg.slice("KUBIQ_CONFLICT\n".length).split("\n").filter(Boolean),
      yes: t("Trotzdem installieren"),
      no: t("Nicht installieren"),
    });
    if (!ok) throw new Error(t("Nicht installiert, deine Instanz bleibt, wie sie ist."));
    return await invoke<ModEntry[]>("install_mod", { ...args, force: true });
  }
}
/** "Save as" dialog (opens on the desktop), then downloads that version's jar. null = cancelled. */
export const downloadModFile = (versionId: string) => invoke<string | null>("download_mod_file", { versionId });

/** Puts our own client mod (menu, HUD, zoom) into a Fabric 1.21.11 instance. */
export const installKubiqClient = (instanceId: string) => invoke<void>("install_kubiq_client", { instanceId });

/** Own Java arguments for one instance (null = Kubiq defaults). */
export const setInstanceMemory = (instanceId: string, memoryMb: number | null) => invoke<void>("set_instance_memory", { instanceId, memoryMb });
export const setJvmArgs = (instanceId: string, args: string | null) => invoke<void>("set_jvm_args", { instanceId, args });

/** The hidden instance behind the "Kubiq Client" page, or null if not set up yet. */
export const clientInstance = () => invoke<Instance | null>("client_instance");
/** Creates the (empty) Kubiq Client instance for the given Fabric Loader version. */
export const createClientInstance = (loaderVersion: string) => invoke<Instance>("create_client_instance", { loaderVersion });

// ---- Schnellstart (launch.rs) ----
/** Starts the Kubiq Client hidden in the background (only if switched on and set up). */
export const prewarmClient = () => invoke<boolean>("prewarm_client");
/** Shows the hidden Kubiq Client. False = nothing was waiting, start it normally. */
export const showClient = () => invoke<boolean>("show_client");
/** Ends the hidden Kubiq Client (Schnellstart switched off). */
export const stopPrewarm = () => invoke<void>("stop_prewarm");

// ---- Auto-Tune (tuning.rs) ----
export type Quality = "quality" | "balanced" | "performance";
export interface Gpu { name: string; vramMb: number; integrated: boolean }
export interface Hardware { cpu: string; threads: number; ramMb: number; gpus: Gpu[]; vulkan: boolean }
export interface Recommendation {
  tier: "low" | "mid" | "high";
  renderer: "sodium" | "vulkan";
  rendererReason: string;
  quality: Quality;
  qualityReason: string;
  memoryMb: number;
  vulkanAvailable: boolean;
}
/** Reads CPU, RAM and graphics card once (no benchmark) and recommends settings. */
export const detectHardware = () => invoke<{ hardware: Hardware; recommendation: Recommendation }>("detect_hardware");
/** Writes the quality preset into options.txt and sets memory + ZGC for this PC. */
export const applyTuning = (instanceId: string, quality: Quality) => invoke<string[]>("apply_tuning", { instanceId, quality });

export const removeMod = (instanceId: string, fileName: string) => invoke<void>("remove_mod", { instanceId, fileName });

export const setModEnabled = (instanceId: string, fileName: string, enabled: boolean) =>
  invoke<void>("set_mod_enabled", { instanceId, fileName, enabled });

export const formatCount = (n: number) => new Intl.NumberFormat(locale(), { notation: "compact" }).format(n);

export const launchInstance =(id: string) => invoke<void>("launch_instance", { id });

export const stopInstance = (id: string) => invoke<void>("stop_instance", { id });

export type Motion = "off" | "calm";

export interface Settings {
  playerName: string;
  memoryMb: number;
  /** "off" = nothing moves, "calm" = short quiet transitions. */
  motion: Motion;
  theme: Theme;
  /** Internal: format of the theme setting (Rust moved old glass designs to dark/light). */
  themeVersion: number;
  /** Schnellstart: Kubiq Client waits loaded and hidden while Kubiq is open. */
  fastStart: boolean;
  /** Zip every world before a start, about once a day (worlds.rs auto_backup_all). */
  backupBeforePlay: boolean;
  /** Show the running game as Discord status (discord.rs). */
  discordStatus: boolean;
  /** Page Kubiq opens on. */
  startPage: "client" | "library";
  /** After the game window opens: keep Kubiq open or minimize it (it comes back when the game closes). */
  afterLaunch: "stay" | "minimize";
  /** Game window size in pixels; both 0 = Minecraft's default. */
  windowWidth: number;
  windowHeight: number;
  /** UI language; English unless German was picked. */
  language: "en" | "de";
}

export type Theme = "dark" | "light";

/** Puts the design on <html data-theme="…">; app.css switches the color variables. */
export function applyTheme(theme: Theme) {
  const html = document.documentElement;
  // Switch instantly: transitions are off for this one change (otherwise every border and
  // background fades on its own and the switch looks messy). Two frames later they're back.
  html.classList.add("no-transitions");
  html.dataset.theme = theme;
  requestAnimationFrame(() => requestAnimationFrame(() => html.classList.remove("no-transitions")));
}

/** Puts the motion setting on <html data-motion="…">; app.css reads it. */
export function applyMotion(motion: Motion) {
  document.documentElement.dataset.motion = motion;
}

export const getSettings = () => invoke<Settings>("get_settings");

export const saveSettings = (settings: Settings) => invoke<Settings>("save_settings", { settings });
/** Kubiq's data folder and how much space it takes (bytes). */
export const dataInfo = () => invoke<{ path: string; size: number }>("data_info");

/** Is the Discord status built into this version (needs Kubiq's Discord app id)? */
export const discordAvailable = () => invoke<boolean>("discord_available");

// ── Resource packs + shaders of an instance (see src-tauri/src/packs.rs) ──
export type PackKind = "resourcepack" | "shader";
export interface PackEntry { file: string; size: number; enabled: boolean; description: string | null; icon: string | null; order: number | null }
export const listPacks = (id: string, kind: PackKind) => invoke<PackEntry[]>("list_packs", { id, kind });
export const setPackEnabled = (id: string, kind: PackKind, file: string, enabled: boolean) => invoke<void>("set_pack_enabled", { id, kind, file, enabled });
export const deletePack = (id: string, kind: PackKind, file: string) => invoke<void>("delete_pack", { id, kind, file });
export const openPackFolder = (id: string, kind: PackKind) => invoke<void>("open_pack_folder", { id, kind });

// ── Play statistics (see src-tauri/src/stats.rs) ──
export interface Session { start: number; secs: number; servers?: string[] }
export const instanceSessions = (id: string) => invoke<Session[]>("instance_sessions", { id });
export const allSessions = () => invoke<Record<string, Session[]>>("all_sessions");

/** Puts an instance into a library folder; null takes it out. */
export const setInstanceGroup = (id: string, group: string | null) => invoke<void>("set_instance_group", { id, group });

// ── Storage overview (see src-tauri/src/storage.rs) ──
export interface StoragePart { key: string; size: number }
export interface InstanceStorage { id: string; name: string; size: number; parts: StoragePart[] }
export interface StorageOverview { total: number; shared: StoragePart[]; instances: InstanceStorage[] }
export const storageOverview = () => invoke<StorageOverview>("storage_overview");
/** Deletes old game logs of an instance (not latest.log, not crash reports). Returns freed bytes. */
export const clearInstanceLogs = (id: string) => invoke<number>("clear_instance_logs", { id });
export const openDataFolder = () => invoke<void>("open_data_folder");

// Events sent by Rust while preparing / running the game (see src-tauri/src/launch.rs).
export interface LaunchProgressEvent {
  instanceId: string;
  stage: string;
  done: number;
  total: number;
}

/** "warm" = Schnellstart: loaded hidden in the background, Play only shows it. */
export type GameStateName = "preparing" | "running" | "stopped" | "crashed" | "failed" | "warm";

export interface GameStateEvent {
  instanceId: string;
  state: GameStateName;
  code: number | null;
  message: string | null;
}

export interface GameLogEvent {
  instanceId: string;
  line: string;
}

export const loaderLabel =(l: Loader) => LOADERS.find((x) => x.id === l)?.label ?? l;

// ── Compatibility check (stage 5, see src-tauri/src/compat.rs) ──

/** ok 🟢 · warn 🟠 · error 🔴 · unknown ⚫ · disabled (switched off, not checked) */
export type ModStatus = "ok" | "warn" | "error" | "unknown" | "disabled";

export interface ModFix {
  /** "install": target = Modrinth slug · "enable"/"disable": target = file name · "loader": newest loader version */
  action: "install" | "enable" | "disable" | "loader";
  target: string;
  label: string;
  /** "install" that swaps a mod for a fitting version: the old file, switched off afterwards. */
  file?: string;
}

export interface ModProblem {
  level: "error" | "warn" | "info";
  text: string;
  fix: ModFix | null;
  /** "Keep one of the two": fix turns off one mod, alt the other. (Older cached checks: missing.) */
  alt?: ModFix | null;
}

/** Carries out a mod-check fix. "loader" changes instance.json, so reload the instance after it. */
export async function applyModFix(instanceId: string, fix: ModFix) {
  if (fix.action === "install") {
    // The check only knows the mod id; find the real project (Modrinth, else CurseForge).
    const project = await invoke<string>("resolve_mod", { instanceId, modId: fix.target });
    if (project.startsWith("cf:")) {
      await curseforgeInstall("mod", instanceId, project);
      return;
    }
    const added = await installMod(instanceId, project);
    // The installer only replaces files it knows from mods.json. A hand-added old copy would
    // stay and load next to the new one, so switch it off (unless the new file has its name).
    if (fix.file && !added.some((e) => e.fileName === fix.file)) await setModEnabled(instanceId, fix.file, false);
  } else if (fix.action === "loader") await updateLoaderVersion(instanceId);
  else await setModEnabled(instanceId, fix.target, fix.action === "enable");
}

export interface ModReport {
  fileName: string;
  status: ModStatus;
  modId: string | null;
  name: string | null;
  version: string | null;
  problems: ModProblem[];
}

export const checkMods = (instanceId: string) => invoke<ModReport[]>("check_mods", { instanceId });

export const STATUS_LABEL: Record<ModStatus, string> = {
  ok: "Passt",
  warn: "Mögliche Probleme",
  error: "Startet so nicht",
  unknown: "Unbekannt",
  disabled: "Ausgeschaltet",
};

// ── Mod updates (see src-tauri/src/mods.rs) ──

export interface ModUpdate {
  fileName: string;
  title: string;
  current: string | null;
  newVersion: string;
  /** The author's release notes (Markdown), shown as "Was ist neu". */
  changelog: string | null;
}

/** Newer versions on Modrinth. Also recognizes jars that came from elsewhere. */
export const checkUpdates = (instanceId: string) => invoke<ModUpdate[]>("check_updates", { instanceId });

export interface SkippedUpdate {
  title: string;
  newVersion: string;
  /** First new error the mod check found with this update. */
  reason: string;
}
export interface UpdateOutcome {
  updated: number;
  /** Held back because they would break the pack. */
  skipped: SkippedUpdate[];
}

/** Smart update: each mod only if the mod check stays as good as before. */
export const updateMods = (instanceId: string, fileNames: string[]) =>
  invoke<UpdateOutcome>("update_mods", { instanceId, fileNames });

// ── Modpacks + import from other launchers (mrpack.rs, importers.rs) ──

/** Opens an .mrpack (file dialog if no path). null = cancelled. */
export const importModpack = (path: string | null = null) => invoke<Instance | null>("import_modpack", { path });

export interface ExportResult {
  path: string;
  /** Files Modrinth doesn't know, packed into the file itself. */
  copied: number;
}

/** "Save as" dialog, then writes the .mrpack. null = cancelled. */
export const exportModpack = (instanceId: string) => invoke<ExportResult | null>("export_modpack", { instanceId });

export interface ExternalInstance {
  source: string;
  name: string;
  gameVersion: string;
  loader: Loader;
  loaderVersion: string | null;
  path: string;
  modCount: number;
}

export const listExternalInstances = () => invoke<ExternalInstance[]>("list_external_instances");

export const importExternalInstance = (path: string) => invoke<Instance>("import_external_instance", { path });

/** `import-progress` event while importing. total = 0 means "no number yet". */
export interface ImportProgressEvent {
  stage: string;
  done: number;
  total: number;
}

// ── Crash explanation (crash.rs) ──

export interface CrashExplanation {
  summary: string;
  hints: string[];
  culprits: { fileName: string; name: string }[];
  reportFile: string | null;
  /** Out of memory: RAM (MB) for the "give it more RAM" button. null = no button. */
  memoryFixMb: number | null;
}

export const explainCrash = (instanceId: string) => invoke<CrashExplanation>("explain_crash", { instanceId });
/** Ready-to-paste crash text for Discord/forums, personal things removed. */
export const crashHelpReport = (instanceId: string) => invoke<string>("crash_help_report", { instanceId });

// ---- Snapshots ("Zeitmaschine"), see src-tauri/src/snapshots.rs ----

export interface Snapshot {
  /** Milliseconds since 1970 (also the creation time). */
  id: number;
  label: string;
  /** Made automatically before an update/removal/crash search. */
  auto: boolean;
  withWorlds: boolean;
  /** Size of the zip in bytes. */
  size: number;
  modCount: number;
}

export const listSnapshots = (instanceId: string) => invoke<Snapshot[]>("list_snapshots", { instanceId });
export const createSnapshot = (instanceId: string, label: string, withWorlds: boolean) =>
  invoke<Snapshot>("create_snapshot", { instanceId, label, withWorlds });
export const restoreSnapshot = (instanceId: string, snapshotId: number) =>
  invoke<void>("restore_snapshot", { instanceId, snapshotId });
export const deleteSnapshot = (instanceId: string, snapshotId: number) =>
  invoke<void>("delete_snapshot", { instanceId, snapshotId });

/** "Vor 3 Tagen" instead of a date: easier to read at a glance. `seconds` = Unix time. */
/** "12 Std", "45 Min", "" for less than a minute. Short, for tiles. */
export function playtime(secs: number): string {
  const min = Math.floor(secs / 60);
  if (min < 1) return "";
  if (min < 60) return t("{min} Min gespielt", { min });
  const h = Math.floor(min / 60);
  return t("{h} Std gespielt", { h });
}

/** Copies an instance (everything except logs) as "<name> (Kopie)". */
export const duplicateInstance = (id: string) => invoke<Instance>("duplicate_instance", { id });

export function timeAgo(seconds: number | null, never = t("Noch nie gespielt")): string {
  if (!seconds) return never;
  const diff = Date.now() / 1000 - seconds;
  const min = Math.floor(diff / 60);
  if (min < 2) return t("Gerade gespielt");
  if (min < 60) return t("Vor {min} Minuten", { min });
  const h = Math.floor(min / 60);
  if (h < 24) return h === 1 ? t("Vor einer Stunde") : t("Vor {h} Stunden", { h });
  const d = Math.floor(h / 24);
  if (d === 1) return t("Gestern");
  if (d < 30) return t("Vor {d} Tagen", { d });
  return new Date(seconds * 1000).toLocaleDateString(locale());
}

// ---- Welten-Browser, see src-tauri/src/worlds.rs ----

export interface World {
  /** Folder name in saves (the id). */
  folder: string;
  /** Name shown in Minecraft. */
  name: string;
  path: string;
  /** ms since 1970, 0 = unknown */
  lastPlayed: number;
  gameMode: "survival" | "creative" | "adventure" | "spectator" | "";
  hardcore: boolean;
  cheats: boolean;
  version: string;
  size: number;
  /** icon.png as data URL */
  icon: string | null;
}
export interface WorldBackup {
  file: string;
  folder: string;
  /** ms since 1970 */
  created: number;
  size: number;
  /** Made automatically before a start. */
  auto: boolean;
}
export const listWorlds = (instanceId: string) => invoke<World[]>("list_worlds", { instanceId });

/** One entry of Minecraft's multiplayer list (servers.dat). */
export interface Server {
  name: string;
  ip: string;
  /** Server icon as data URL */
  icon: string | null;
}
export const listServers = (instanceId: string) => invoke<Server[]>("list_servers", { instanceId });
/** Server List Ping (ping.rs). null = offline or not reachable within 3 s. */
export type PingResult = { online: number; max: number; latencyMs: number };
export const pingServer = (address: string) => invoke<PingResult | null>("ping_server", { address });

// ---- Screenshots (shots.rs) ----
export interface Shot { file: string; taken: number; size: number; path: string }
export const listScreenshots = (instanceId: string) => invoke<Shot[]>("list_screenshots", { instanceId });
/** One screenshot as data URL. */
export const getScreenshot = (instanceId: string, file: string) => invoke<string>("get_screenshot", { instanceId, file });
export const screenshotAsCover = (instanceId: string, file: string) => invoke<void>("screenshot_as_cover", { instanceId, file });
export const openScreenshot = (instanceId: string, file: string) => invoke<void>("open_screenshot", { instanceId, file });
export const openScreenshotsFolder = (instanceId: string) => invoke<void>("open_screenshots_folder", { instanceId });

/** .jar files dropped onto an instance (mods.rs add_local_mods). */
export type LocalAdd = { added: string[]; skipped: string[] };
export const addLocalMods = (instanceId: string, paths: string[]) => invoke<LocalAdd>("add_local_mods", { instanceId, paths });
/**
 * "Direkt beitreten": the Kubiq Client mod opens this world / server once the game reaches
 * the main menu. kind "none" clears a pending request.
 */
export const setJoinTarget = (instanceId: string, kind: "world" | "server" | "none", target = "") =>
  invoke<void>("set_join_target", { instanceId, kind, target });
export const backupWorld = (instanceId: string, folder: string) => invoke<WorldBackup>("backup_world", { instanceId, folder });
export const listWorldBackups = (instanceId: string) => invoke<WorldBackup[]>("list_world_backups", { instanceId });
/** Returns the folder the world was restored into (never overwrites an existing world). */
export const restoreWorldBackup = (instanceId: string, file: string) => invoke<string>("restore_world_backup", { instanceId, file });
export const deleteWorldBackup = (instanceId: string, file: string) => invoke<void>("delete_world_backup", { instanceId, file });
/** Makes a backup first, then deletes the world. */
export const deleteWorld = (instanceId: string, folder: string) => invoke<WorldBackup>("delete_world", { instanceId, folder });

/** "12,4 MB" */
export function formatBytes(n: number): string {
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toLocaleString(locale(), { maximumFractionDigits: 1 })} MB`;
  return `${(n / 1024 / 1024 / 1024).toLocaleString(locale(), { maximumFractionDigits: 2 })} GB`;
}

// ---- Dependency graph + crash search, see src-tauri/src/graph.rs ----

export interface GraphMod {
  fileName: string;
  name: string;
  enabled: boolean;
  /** Mod ids this jar provides (incl. bundled mods). */
  ids: string[];
  /** File names of jars this one needs. */
  requires: string[];
  /** File names of jars this one breaks/conflicts with. */
  conflicts: string[];
}

export const modGraph = (instanceId: string) => invoke<GraphMod[]>("mod_graph", { instanceId });
/** Switches exactly these jars on, all others off. */
export const setEnabledSet = (instanceId: string, enabled: string[]) =>
  invoke<void>("set_enabled_set", { instanceId, enabled });
/** Takes the "Vor der Crash-Suche" snapshot. */
export const beginCrashSearch = (instanceId: string) => invoke<void>("begin_crash_search", { instanceId });

// ---- Compare modpacks (diff.rs) ----

export interface DiffMod { title: string; version: string | null }
export interface DiffChange { title: string; from: string | null; to: string | null }
export interface DiffResult {
  left: string;
  right: string;
  added: DiffMod[];
  removed: DiffMod[];
  changed: DiffChange[];
  same: number;
  configsAdded: string[];
  configsRemoved: string[];
  configsChanged: string[];
}
/** other = another instance id; null = pick an .mrpack file. Returns null if cancelled. */
export const compareModpacks = (instanceId: string, other: string | null) =>
  invoke<DiffResult | null>("compare_modpacks", { instanceId, other });

// ---- Performance advisor (perf.rs) ----

export interface PerfTip { projectId: string; title: string; iconUrl: string | null; why: string }
export const performanceTips = (instanceId: string) => invoke<PerfTip[]>("performance_tips", { instanceId });

// ---- Security check (security.rs) ----

export interface SecurityFinding { fileName: string; level: "danger" | "warn" | "info"; text: string }
export interface SecurityReport { scanned: number; findings: SecurityFinding[]; system: string[] }
export const securityScan = (instanceId: string) => invoke<SecurityReport>("security_scan", { instanceId });

// ---- Config editor (configs.rs) ----

export type ConfigFormat = "toml" | "json" | "properties" | "forgecfg" | "options";
export interface ConfigFile { path: string; format: ConfigFormat; size: number }
export interface ConfigEntry {
  /** "L12" or a JSON pointer. */
  id: string;
  key: string;
  kind: "bool" | "int" | "float" | "text";
  value: string;
  comment: string | null;
}
export const listConfigs = (instanceId: string) => invoke<ConfigFile[]>("list_configs", { instanceId });
export const readConfig = (instanceId: string, path: string) => invoke<ConfigEntry[]>("read_config", { instanceId, path });
export const writeConfig = (instanceId: string, path: string, changes: { id: string; value: string }[]) =>
  invoke<void>("write_config", { instanceId, path, changes });

// ---- Server package (server.rs) ----

export interface ServerResult { path: string; mods: number; clientOnly: string[]; maybeClient: string[] }
/** Asks for a folder, then builds the server there. null = cancelled. Progress: "server-progress" event. */
export const buildServer = (instanceId: string) => invoke<ServerResult | null>("build_server", { instanceId });

// ---------- Microsoft login (auth.rs) ----------

/** Who is signed in (public data only; the secret token stays in the Windows Credential Manager). */
export type AccountInfo = { name: string; uuid: string };
/** The code the player types on microsoft.com/link. */
export type DeviceCode = { userCode: string; verificationUri: string; expiresIn: number };

export const getAccount = () => invoke<AccountInfo | null>("get_account");
export const loginStart = () => invoke<DeviceCode>("login_start");
/** Resolves once the player entered the code (null = cancelled). Can take minutes. */
export const loginFinish = () => invoke<AccountInfo | null>("login_finish");
export const loginCancel = () => invoke<void>("login_cancel");
export const logout = () => invoke<void>("logout");

// ---------- Mod inspector + Mehrfachauswahl (inspect.rs, mods.rs) ----------

export interface ModDetails {
  fileName: string;
  path: string;
  enabled: boolean;
  size: number;
  modified: number | null;
  id: string | null;
  name: string | null;
  version: string | null;
  kind: string | null;
  description: string | null;
  authors: string[];
  homepage: string | null;
  /** data: URL of the jar's own icon. */
  icon: string | null;
  java: number | null;
  bundled: { name: string; version: string | null }[];
  requires: string[];
  neededBy: string[];
  configs: string[];
  projectId: string | null;
  dependency: boolean;
}

export const modDetails = (instanceId: string, fileName: string) => invoke<ModDetails>("mod_details", { instanceId, fileName });
export const setModsEnabled = (instanceId: string, fileNames: string[], enabled: boolean) =>
  invoke<void>("set_mods_enabled", { instanceId, fileNames, enabled });
/** Deletes all at once, with a single Zeitmaschine snapshot before. */
export const removeMods = (instanceId: string, fileNames: string[]) => invoke<void>("remove_mods", { instanceId, fileNames });

// ---------- Project pages + modpacks (modrinth.rs, mrpack.rs) ----------

export interface GalleryImage { url: string; raw_url: string | null; featured: boolean; title: string | null; description: string | null }
export interface ProjectPage {
  id: string;
  slug: string;
  title: string;
  description: string;
  /** Markdown – render only through renderMarkdown() (sanitized). */
  body: string;
  /** Main color (0xRRGGBB) for the banner tint. */
  color: number | null;
  icon_url: string | null;
  project_type: string;
  downloads: number;
  followers: number;
  categories: string[];
  game_versions: string[];
  loaders: string[];
  published: string;
  updated: string;
  license: { id: string; name: string } | null;
  client_side: string | null;
  server_side: string | null;
  source_url: string | null;
  issues_url: string | null;
  wiki_url: string | null;
  discord_url: string | null;
  donation_urls: { platform: string; url: string }[];
  gallery: GalleryImage[];
  team: string[];
}
export interface VersionInfo {
  id: string;
  name: string;
  version_number: string;
  version_type: string;
  date_published: string;
  downloads: number;
  game_versions: string[];
  loaders: string[];
  changelog: string | null;
}

export const projectPage = (id: string) => invoke<ProjectPage>("project_page", { id });
export const projectVersions = (id: string) => invoke<VersionInfo[]>("project_versions", { id });
export const searchModpacks = (query: string, gameVersion: string | null, loader: string | null, sort: string, offset: number) =>
  invoke<SearchResult>("search_modpacks", { query, gameVersion, loader, sort, offset });
/** Downloads the .mrpack of this version from Modrinth and creates a new instance from it. */
export const installModpackVersion = (versionId: string) => invoke<Instance>("install_modpack_version", { versionId });

// ---- Kubiq self-update (updater.rs) ----
export type UpdateInfo = { version: string; current: string; notes: string | null };
/** null = up to date or update server not reachable. */
export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");
/** Downloads + installs the update and restarts Kubiq (does not return on success). */
export const installUpdate = () => invoke<void>("install_update");
/** "update-progress" event while installUpdate runs. total null = size unknown. */
export type UpdateProgress = { downloaded: number; total: number | null; installing: boolean };

/** The player's skin PNG as a data URL (null = default skin or offline without a saved copy). */
export const getSkin = (uuid: string) => invoke<string | null>("get_skin", { uuid });

// ---- Manager: favorites, crosshairs, skin library, resource packs (manager.rs) ----
export type FavoriteKind = "mod" | "modpack" | "resourcepack" | "shader" | "crosshair";
/** Things that go into an existing instance (and into own packs). */
export type ContentKind = "mod" | "resourcepack" | "shader";
export interface Favorite {
  kind: FavoriteKind;
  /** Modrinth project id, or the crosshair design id */
  id: string;
  title: string;
  iconUrl?: string | null;
  author?: string | null;
  /** Crosshair designs only */
  design?: CrosshairDesign | null;
}
export interface CrosshairDesign {
  style: "cross" | "cross_dot" | "dot" | "circle" | "circle_dot" | "t";
  size: number;
  gap: number;
  thickness: number;
  /** "#AARRGGBB" */
  color: string;
  outline: boolean;
}
export const listFavorites = () => invoke<Favorite[]>("list_favorites");
/** Returns whether it is a favorite now. */
export const toggleFavorite = (favorite: Favorite) => invoke<boolean>("toggle_favorite", { favorite });
/** Hands the design to the Kubiq Client (applied within a second, or on its next start). */
export const applyCrosshair = (design: CrosshairDesign) => invoke<void>("apply_crosshair", { design });

export interface SkinEntry {
  id: string;
  name: string;
  variant: "classic" | "slim";
  favorite: boolean;
  added: number;
  /** data URL of the PNG */
  image: string;
}
export const listSkins = () => invoke<SkinEntry[]>("list_skins");
/** File dialog; returns how many skins were added. */
export const importSkins = () => invoke<number>("import_skins");
export const saveCurrentSkin = () => invoke<SkinEntry>("save_current_skin");
export const updateSkin = (id: string, change: { name?: string; variant?: "classic" | "slim"; favorite?: boolean }) =>
  invoke<void>("update_skin", { id, name: change.name ?? null, variant: change.variant ?? null, favorite: change.favorite ?? null });
export const deleteSkin = (id: string) => invoke<void>("delete_skin", { id });
/** Puts the skin on the Microsoft account. */
export const applySkin = (id: string) => invoke<void>("apply_skin", { id });

/** One search for every kind with the filter bar's values (empty = no filter). */
// ── CurseForge (see src-tauri/src/curseforge.rs). Ids are "cf:<number>". ──
export const curseforgeAvailable = () => invoke<boolean>("curseforge_available");
export const curseforgeSearch = (kind: "mod" | "modpack" | "resourcepack" | "shader", query: string, gameVersion: string | null, loader: string | null, sort: string, offset: number) =>
  invoke<SearchResult>("curseforge_search", { kind, query, gameVersion, loader, sort, offset });
/** Installs a CurseForge project (mods with their required dependencies). Returns the installed titles. */
export const curseforgeInstall = (kind: "mod" | "resourcepack" | "shader", instanceId: string, projectId: string) =>
  invoke<string[]>("curseforge_install", { kind, instanceId, projectId });
/** A modpack file the author only allows on CurseForge itself: download it there, drop it on the instance. */
export type BlockedFile = { title: string; url: string };
/** Installs a CurseForge modpack as a new instance (newest file fitting the filters). */
export const curseforgeInstallModpack = (projectId: string, gameVersion: string | null, loader: string | null) =>
  invoke<{ instance: Instance; blocked: BlockedFile[] }>("curseforge_install_modpack", { projectId, gameVersion, loader });

export const searchProjects = (
  kind: "mod" | "modpack" | "resourcepack" | "shader",
  query: string,
  f: { gameVersion: string | null; loader: string | null; categories: string[] },
  sort: string,
  offset: number,
) => invoke<SearchResult>("search_projects", { kind, query, ...f, sort, offset });
export interface Category { name: string; project_type: string; header: string }
export const projectCategories = () => invoke<Category[]>("project_categories");

/** Resource pack or shader search. */
export const searchContent = (kind: "resourcepack" | "shader", query: string, gameVersion: string | null, sort: string, offset: number) =>
  invoke<SearchResult>("search_content", { kind, query, gameVersion, sort, offset });
/** Puts a resource pack / shader into the instance's resourcepacks / shaderpacks folder; returns the file name. */
export const installContent = (kind: "resourcepack" | "shader", instanceId: string, projectId: string, versionId?: string) =>
  invoke<string>("install_content", { kind, instanceId, projectId, versionId: versionId ?? null });

/** Own pack ("Meine Packs"): a named list of favorite mods / resource packs / shaders. */
export interface Collection {
  id: string;
  name: string;
  items: Favorite[];
}
export const listCollections = () => invoke<Collection[]>("list_collections");
/** id "" = new pack. Returns the saved pack (with id). */
export const saveCollection = (collection: Collection) => invoke<Collection>("save_collection", { collection });
export const deleteCollection = (id: string) => invoke<void>("delete_collection", { id });

// ---- Sharing (share codes are built in share.ts) ----
export interface ProjectInfo {
  id: string;
  title: string;
  icon_url: string | null;
  project_type: string;
}
/** Names + icons for Modrinth project ids (one request). */
export const projectsInfo = (ids: string[]) => invoke<ProjectInfo[]>("projects_info", { ids });
/** A skin from a share code (PNG as base64) into the library. */
export const importSkinData = (data: string, name: string, variant: "classic" | "slim") => invoke<SkinEntry>("import_skin_data", { data, name, variant });
/** "Save as" dialog for a library skin; null = cancelled. */
export const saveSkinFile = (id: string) => invoke<string | null>("save_skin_file", { id });

// ---- Mod profiles (mods.rs): saved on/off states like "PvP" or "Bauen" ----
export const listModProfiles = (instanceId: string) => invoke<string[]>("list_mod_profiles", { instanceId });
export const saveModProfile = (instanceId: string, name: string) => invoke<void>("save_mod_profile", { instanceId, name });
export const applyModProfile = (instanceId: string, name: string) => invoke<void>("apply_mod_profile", { instanceId, name });
export const deleteModProfile = (instanceId: string, name: string) => invoke<void>("delete_mod_profile", { instanceId, name });

/** Kubiq social (friends, chat), see social.rs + social.svelte.ts. */
export interface PlayerCertificate {
  api: string;
  uuid: string;
  name: string;
  privateKey: string;
  publicKey: string;
  signature: string;
  expiresAt: string;
}
/** Mojang's player key pair, used once to sign in at the Kubiq server. */
export const socialCertificate = () => invoke<PlayerCertificate>("social_certificate");
export const socialToken = () => invoke<string | null>("social_token");
export const socialStore = (token: string) => invoke<void>("social_store", { token });
export const socialApi = () => invoke<string>("social_api");
/** Forget the friends/chat session on this PC. */
export const socialForget = () => invoke<void>("social_forget");
