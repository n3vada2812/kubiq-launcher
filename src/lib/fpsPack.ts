import { t } from "$lib/i18n.svelte";
import { installKubiqClient, installMod, listInstalledMods, listLoaderVersions, removeMods } from "./api";

// "FPS-Paket": a ready Fabric instance with the well-known performance mods, like the
// bundles of OneClient/Lunar. Two flavours, because VulkanMod (Vulkan instead of OpenGL)
// replaces Minecraft's renderer and doesn't work together with Sodium and its add-ons.
//
// Fixed to one Minecraft version on purpose: every mod below is checked to exist for it,
// and VulkanMod isn't available for newer versions yet. Update this when moving on.

export const FPS_GAME_VERSION = "1.21.11";

/** Java garbage collector that works next to the game instead of pausing it. Measured in
 *  Kubiq's benchmark: about 2x FPS on a weak PC, fewer stutters on a strong one. */
export const FPS_JVM_ARGS = "-XX:+UseZGC -XX:+ZGenerational";

export type Renderer = "sodium" | "vulkan";

export interface PackMod {
  /** Modrinth slug */
  slug: string;
  title: string;
  /** One short German sentence: what it does for you. */
  why: string;
  /** Not installed separately when the Kubiq Client goes in: it is bundled inside the client
   *  jar (client 0.9.0+), or (Krypton) clashes with e4mc, which the client bundles. */
  inClient?: boolean;
}

// Mods that only touch game logic, memory or network: safe with both renderers.
const COMMON: PackMod[] = [
  { slug: "lithium", title: "Lithium", why: "Spiel-Logik (Mobs, Redstone, Chunks) läuft schneller.", inClient: true },
  { slug: "ferrite-core", title: "FerriteCore", why: "Braucht deutlich weniger Arbeitsspeicher.", inClient: true },
  { slug: "badoptimizations", title: "BadOptimizations", why: "Viele kleine Abkürzungen, die das Spiel ruhiger machen.", inClient: true },
  // Only without the Kubiq Client: it hangs world joins together with e4mc (bundled in the client).
  { slug: "krypton", title: "Krypton", why: "Schnellerer Netzwerk-Code für Server.", inClient: true },
  { slug: "dynamic-fps", title: "Dynamic FPS", why: "Spart Strom und Hitze, wenn das Spiel im Hintergrund ist.", inClient: true },
  { slug: "fastquit", title: "FastQuit", why: "Verlassen einer Welt dauert keine Sekunden mehr.", inClient: true },
];

export const PACKS: Record<Renderer, PackMod[]> = {
  sodium: [
    { slug: "sodium", title: "Sodium", why: "Zeichnet die Welt viel schneller: der größte FPS-Sprung." },
    { slug: "sodium-extra", title: "Sodium Extra", why: "Mehr Grafik-Schalter (Partikel, Wolken, Nebel)." },
    { slug: "reeses-sodium-options", title: "Reese's Sodium Options", why: "Übersichtliches Grafik-Menü für Sodium." },
    { slug: "immediatelyfast", title: "ImmediatelyFast", why: "Schnelleres Zeichnen von Text, HUD und Schildern." },
    { slug: "entityculling", title: "Entity Culling", why: "Zeichnet keine Mobs und Truhen hinter Wänden." },
    { slug: "moreculling", title: "More Culling", why: "Spart noch mehr unsichtbare Flächen ein (z. B. Blätter)." },
    { slug: "particle-core", title: "Particle Core", why: "Partikel (Explosionen, Tränke, PvP-Treffer) kosten viel weniger FPS." },
    ...COMMON,
  ],
  vulkan: [
    { slug: "vulkanmod", title: "VulkanMod", why: "Ersetzt OpenGL durch Vulkan. Noch experimentell: nicht jede Mod läuft damit." },
    ...COMMON,
  ],
};

/** Extra speed mods for "Maximale Leistung" (both renderers). The first four were tested
 *  together in the Kubiq Client on 1.21.11 (world join 2.7 s, no errors). All mostly help
 *  in singleplayer (they speed up the built-in server). */
export const PERFORMANCE_EXTRAS: (PackMod & { id: string })[] = [
  // Ksyxis, ScalableLux, C2ME and Clumps used to be here; since client 0.9.0 they are bundled
  // inside the Kubiq Client and always on.
  // Changes the order redstone updates in (not 100 % vanilla): may break very exact contraptions.
  { id: "r0v8vy1s", slug: "alternate-current", title: "Alternate Current", why: "Redstone braucht viel weniger Leistung (Welt etwas anders als Vanilla)." },
];

/** Installs the extra speed mods; already installed ones are skipped. Returns failed titles. */
export async function installPerformanceExtras(
  instanceId: string,
  onProgress?: (text: string, done: number, total: number) => void,
): Promise<string[]> {
  const installed = new Set((await listInstalledMods(instanceId).catch(() => [])).map((m) => m.projectId));
  const todo = PERFORMANCE_EXTRAS.filter((m) => !installed.has(m.id));
  const failed: string[] = [];
  for (const [i, m] of todo.entries()) {
    onProgress?.(t("Installiere {title} …", { title: m.title }), i, todo.length);
    try {
      await installMod(instanceId, m.slug);
    } catch {
      failed.push(m.title);
    }
  }
  return failed;
}

/** Modrinth project ids of the mods that belong to one renderer only (not in COMMON).
 *  Used to swap Sodium ↔ VulkanMod in an existing instance. */
const RENDER_ONLY: Record<Renderer, string[]> = {
  // sodium, sodium-extra, reeses-sodium-options, immediatelyfast, entityculling, moreculling, particle-core
  sodium: ["AANobbMI", "PtjYWJkn", "Bh37bMuy", "5ZwdcRci", "NNAgCjsB", "51shyZVL", "RSeLon5O"],
  vulkan: ["JYQhtZtO"], // vulkanmod
};

/** Swaps the renderer of an instance: removes the other renderer's mods (Kubiq takes a
 *  time machine snapshot first), installs this one's. Worlds and settings stay. */
export async function switchRenderer(
  instanceId: string,
  to: Renderer,
  onProgress?: (text: string, done: number, total: number) => void,
): Promise<string[]> {
  const from: Renderer = to === "vulkan" ? "sodium" : "vulkan";
  const mods = await listInstalledMods(instanceId);
  const old = mods.filter((m) => m.projectId && RENDER_ONLY[from].includes(m.projectId)).map((m) => m.fileName);
  onProgress?.(t("Entferne alte Grafik-Mods …"), 0, 0);
  if (old.length) await removeMods(instanceId, old);
  const common = new Set(COMMON.map((m) => m.slug));
  const todo = PACKS[to].filter((m) => !common.has(m.slug));
  const failed: string[] = [];
  for (const [i, m] of todo.entries()) {
    onProgress?.(t("Installiere {title} …", { title: m.title }), i, todo.length);
    try {
      await installMod(instanceId, m.slug);
    } catch {
      failed.push(m.title);
    }
  }
  return failed;
}

/** Recommended Fabric Loader for FPS_GAME_VERSION. */
export async function fabricLoader(): Promise<string> {
  const list = await listLoaderVersions("fabric", FPS_GAME_VERSION);
  const v = list.find((x) => x.recommended)?.id ?? list[0]?.id;
  if (!v) throw new Error(t("Fabric für Minecraft {FPS_GAME_VERSION} nicht gefunden.", { FPS_GAME_VERSION }));
  return v;
}

/** Installs a pack into an instance, one mod after the other (with required dependencies).
 *  A mod that fails (e.g. Modrinth hiccup) doesn't stop the rest; failures are returned. */
export async function installPack(
  instanceId: string,
  renderer: Renderer,
  opts: { skipped?: string[]; withClient?: boolean; onProgress?: (text: string, done: number, total: number) => void } = {},
): Promise<{ installed: number; failed: string[] }> {
  const todo = PACKS[renderer].filter((m) => !(opts.skipped ?? []).includes(m.slug) && !(opts.withClient && m.inClient));
  const total = todo.length + (opts.withClient ? 1 : 0);
  const failed: string[] = [];
  for (const [i, m] of todo.entries()) {
    opts.onProgress?.(t("Installiere {title} …", { title: m.title }), i, total);
    try {
      await installMod(instanceId, m.slug);
    } catch {
      failed.push(m.title);
    }
  }
  if (opts.withClient) {
    opts.onProgress?.(t("Installiere Kubiq Client …"), todo.length, total);
    try {
      await installKubiqClient(instanceId);
    } catch {
      failed.push(t("Kubiq Client"));
    }
  }
  return { installed: todo.length - failed.filter((x) => x !== t("Kubiq Client")).length, failed };
}
