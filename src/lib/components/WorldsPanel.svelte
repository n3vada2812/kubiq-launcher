<script lang="ts">
  import { t, locale } from "$lib/i18n.svelte";
  // "Welten": every world of the instance with its picture, mode, version and size,
  // plus zip backups. Deleting a world always makes a backup first, so nothing is lost
  // by a wrong click; backups can be restored next to the existing worlds.
  import {
    backupWorld,
    deleteWorld,
    deleteWorldBackup,
    formatBytes,
    listWorldBackups,
    listWorlds,
    restoreWorldBackup,
    timeAgo,
    type Instance,
    type World,
    type WorldBackup,
  } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import EmptyState from "./EmptyState.svelte";
  import Icon from "./Icon.svelte";

  let { instance, busy }: {
    instance: Instance;
    /** Game is running: deleting/restoring is blocked then (the world files are in use). */
    busy: boolean;
  } = $props();

  let worlds = $state<World[] | null>(null);
  let backups = $state<WorldBackup[]>([]);
  // What is running right now ("backup:<folder>", "delete:<folder>", "restore:<file>"):
  // that button shows a busy text, the others wait.
  let working = $state<string | null>(null);
  let confirmDelete = $state<string | null>(null);

  async function load() {
    try {
      [worlds, backups] = await Promise.all([listWorlds(instance.id), listWorldBackups(instance.id)]);
    } catch (e) {
      worlds ??= [];
      toast(String(e), "bad");
    }
  }
  load();

  async function run(key: string, task: () => Promise<string>) {
    working = key;
    try {
      toast(await task());
      await load();
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      working = null;
      confirmDelete = null;
    }
  }

  const MODES: Record<string, string> = { survival: "Überleben", creative: "Kreativ", adventure: "Abenteuer", spectator: "Zuschauer" };
  function mode(w: World): string {
    if (w.hardcore) return "Hardcore";
    return t(MODES[w.gameMode] ?? "");
  }
  /** Name of the world a backup belongs to (the folder can differ from the shown name). */
  function worldName(folder: string): string {
    return worlds?.find((w) => w.folder === folder)?.name ?? folder;
  }
  function when(ms: number): string {
    return new Date(ms).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" });
  }
</script>

{#if worlds === null}
  <p class="hint">{t("Lade Welten …")}</p>
{:else if worlds.length === 0}
  <EmptyState kind="blocks" title={t("Noch keine Welten")} text={t("Starte das Spiel und erstelle eine Welt. Sie erscheint dann hier, mit Bild und Backup-Knopf.")} />
{:else}
  <div class="list">
    {#each worlds as w (w.folder)}
      <div class="world">
        <div class="pic">
          {#if w.icon}<img src={w.icon} alt="" />{:else}<Icon name="world" size={28} />{/if}
        </div>
        <div class="info">
          <div class="name">
            {w.name}
            {#if w.hardcore}<span class="tag bad">{t("Hardcore")}</span>{/if}
            {#if w.cheats}<span class="tag">{t("Cheats")}</span>{/if}
          </div>
          <div class="meta">
            {[!w.hardcore ? mode(w) : "", w.version, formatBytes(w.size)].filter(Boolean).join(" · ")}
          </div>
          <div class="meta faint">{timeAgo(w.lastPlayed ? w.lastPlayed / 1000 : null, t("Noch nie gespielt"))}{w.folder !== w.name ? t(" · Ordner „{folder}“", { folder: w.folder }) : ""}</div>
        </div>
        <div class="actions">
          {#if confirmDelete === w.folder}
            <span class="ask">{t("Wirklich löschen? Vorher wird ein Backup gemacht.")}</span>
            <button class="btn small" onclick={() => (confirmDelete = null)}>{t("Nein")}</button>
            <button
              class="btn small danger"
              disabled={!!working || busy}
              onclick={() => run(`delete:${w.folder}`, async () => { await deleteWorld(instance.id, w.folder); return t("„{name}“ gelöscht. Das Backup liegt unten.", { name: w.name }); })}
            >
              {working === `delete:${w.folder}` ? t("Lösche …") : t("Ja, löschen")}
            </button>
          {:else}
            <button
              class="btn small"
              disabled={!!working}
              title={t("Die ganze Welt als Zip sichern")}
              onclick={() => run(`backup:${w.folder}`, async () => { await backupWorld(instance.id, w.folder); return t("Backup von „{name}“ gespeichert.", { name: w.name }); })}
            >
              <Icon name="archive" size={16} /> {working === `backup:${w.folder}` ? t("Sichere …") : t("Backup")}
            </button>
            <button class="icon-btn" aria-label={t("Ordner zeigen")} title={t("Ordner zeigen")} onclick={() => revealItemInDir(w.path)}><Icon name="folder" size={16} /></button>
            <button class="icon-btn" aria-label={t("Welt löschen")} title={busy ? t("Erst das Spiel schließen") : t("Löschen")} disabled={!!working || busy} onclick={() => (confirmDelete = w.folder)}>
              <Icon name="trash" size={16} />
            </button>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{/if}

{#if backups.length > 0}
  <h3>{t("Backups")}</h3>
  <div class="backups">
    {#each backups as b (b.file)}
      <div class="backup">
        <Icon name="archive" size={16} />
        <div class="info">
          <div class="bname">{worldName(b.folder)}</div>
          <div class="meta faint">{when(b.created)} · {formatBytes(b.size)}{#if b.auto} · {t("automatisch")}{/if}</div>
        </div>
        <button
          class="btn small"
          disabled={!!working || busy}
          title={busy ? t("Erst das Spiel schließen") : t("Als Welt zurückholen (überschreibt nichts)")}
          onclick={() => run(`restore:${b.file}`, async () => { const name = await restoreWorldBackup(instance.id, b.file); return t("Wiederhergestellt als „{name}“.", { name }); })}
        >
          <Icon name="undo" size={16} /> {working === `restore:${b.file}` ? t("Stelle her …") : t("Wiederherstellen")}
        </button>
        <button
          class="icon-btn"
          aria-label={t("Backup löschen")}
          title={t("Backup löschen")}
          disabled={!!working}
          onclick={() => run(`delbackup:${b.file}`, async () => { await deleteWorldBackup(instance.id, b.file); return t("Backup gelöscht."); })}
        >
          <Icon name="trash" size={16} />
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .hint { color: var(--text-dim); }
  .list { display: flex; flex-direction: column; gap: var(--s2); }
  .world { display: flex; align-items: center; gap: var(--s4); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3); }
  /* Minecraft's world pictures are 64×64: keep them crisp instead of blurry when scaled. */
  .pic { width: 72px; height: 72px; flex-shrink: 0; border-radius: 8px; overflow: hidden; background: var(--bg-hover); display: grid; place-items: center; color: var(--text-faint); }
  .pic img { width: 100%; height: 100%; object-fit: cover; image-rendering: pixelated; }
  .info { flex: 1; min-width: 0; }
  .name { font-weight: 700; font-size: 15px; display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .meta { font-size: 13px; color: var(--text-dim); margin-top: 2px; }
  .faint { color: var(--text-faint); font-size: 12px; }
  .tag { font-size: 11px; font-weight: 600; color: var(--text-dim); background: var(--bg-hover); padding: 1px 6px; border-radius: 4px; }
  .tag.bad { color: var(--danger); background: rgb(239 83 80 / 0.12); }
  .actions { display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; justify-content: flex-end; }
  .ask { font-size: 13px; color: var(--text-dim); }
  h3 { margin: var(--s5) 0 var(--s2); font-size: 15px; color: var(--text-dim); }
  .backups { display: flex; flex-direction: column; gap: var(--s1); }
  .backup { display: flex; align-items: center; gap: var(--s3); padding: var(--s2) var(--s3); border: 1px solid var(--border); border-radius: var(--radius-sm); color: var(--text-dim); }
  .bname { color: var(--text); font-weight: 600; }
</style>
