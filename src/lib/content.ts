import { t } from "$lib/i18n.svelte";
// Putting Modrinth things into an instance: mods (with their required dependencies), resource
// packs and shaders. Shared by Entdecken, the "Meine …" lists and the Manager's own packs.
import { curseforgeInstall, installContent, installMod, type ContentKind, type Favorite, type Instance } from "$lib/api";

/** German words per kind, for headings and messages. */
export const KIND_TEXT: Record<ContentKind, { one: string; many: string; mine: string; enable: string }> = {
  mod: { one: "Mod", many: "Mods", mine: "Meine Mods", enable: "" },
  resourcepack: { one: "Ressourcenpaket", many: "Ressourcenpakete", mine: "Meine Ressourcenpakete", enable: "Einschalten im Spiel: Optionen → Ressourcenpakete." },
  shader: { one: "Shader", many: "Shader", mine: "Meine Shader", enable: "Einschalten im Spiel: Optionen → Grafik → Shader (braucht Iris oder OptiFine)." },
};

/** Mods need a mod loader; resource packs and shaders go into any instance. */
export function canTake(i: Instance, kind: ContentKind) {
  return kind !== "mod" || i.loader !== "vanilla";
}

/** One item into one instance (newest fitting version). Returns the names of added dependencies. */
export async function installOne(i: Instance, kind: ContentKind, projectId: string, versionId?: string): Promise<string[]> {
  // From CurseForge: the first title is the item itself, the rest are its dependencies.
  if (projectId.startsWith("cf:")) return (await curseforgeInstall(kind, i.id, projectId)).slice(1);
  if (kind === "mod") {
    const added = await installMod(i.id, projectId, versionId);
    return added.filter((m) => m.dependency).map((m) => m.title);
  }
  await installContent(kind, i.id, projectId, versionId);
  return [];
}

/**
 * Many items into one instance, one after another (Modrinth doesn't like floods, and mods share
 * dependencies). Items that don't fit (no version for this Minecraft/loader) are collected in
 * `failed` with the reason, the rest still go in.
 */
export async function installMany(
  i: Instance,
  items: Favorite[],
  onProgress?: (done: number, total: number, title: string) => void,
): Promise<{ ok: string[]; failed: { title: string; reason: string }[] }> {
  const ok: string[] = [];
  const failed: { title: string; reason: string }[] = [];
  const list = items.filter((f) => f.kind === "mod" || f.kind === "resourcepack" || f.kind === "shader");
  for (const [n, f] of list.entries()) {
    onProgress?.(n, list.length, f.title);
    const kind = f.kind as ContentKind;
    if (!canTake(i, kind)) {
      failed.push({ title: f.title, reason: t("Instanz hat keinen Mod-Loader") });
      continue;
    }
    try {
      await installOne(i, kind, f.id);
      ok.push(f.title);
    } catch (e) {
      failed.push({ title: f.title, reason: String(e) });
    }
  }
  onProgress?.(list.length, list.length, "");
  return { ok, failed };
}

/** Short summary for a toast after installMany. */
export function summary(target: string, r: { ok: string[]; failed: { title: string }[] }) {
  const parts = [t("{length} von {v} sind jetzt in „{target}“.", { length: r.ok.length, v: r.ok.length + r.failed.length, target })];
  if (r.failed.length) parts.push(t("Nicht passend: {list}.", { list: r.failed.map((f) => f.title).join(", ") }));
  return parts.join(" ");
}
