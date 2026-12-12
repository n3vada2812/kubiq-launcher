<script lang="ts">
  // "Speicherplatz": what takes how much room in Kubiq's data folder. One bar per instance and
  // for the shared parts (Java, game files, backups), biggest first; click an instance for its
  // parts. Logic: src-tauri/src/storage.rs. Purple shades only (green/orange/red = mod check).
  import { t } from "$lib/i18n.svelte";
  import { storageOverview, clearInstanceLogs, openInstanceFolder, type StorageOverview } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";

  let data = $state<StorageOverview | null>(null);
  let error = $state("");
  let openId = $state<string | null>(null);
  let busy = $state(false);

  function load() {
    storageOverview().then((d) => (data = d)).catch((e) => (error = String(e)));
  }
  load();

  const LABELS: Record<string, string> = {
    java: "Java",
    gamefiles: "Spieldateien (Minecraft, Bibliotheken, Sounds)",
    snapshots: "Zeitmaschine",
    worldbackups: "Welt-Sicherungen",
    downloads: "Downloads",
    skins: "Skins",
    mods: "Mods",
    worlds: "Welten",
    resourcepacks: "Ressourcenpakete",
    shaderpacks: "Shader",
    screenshots: "Screenshots",
    logs: "Logs und Absturzberichte",
    other: "Einstellungen und Sonstiges",
  };

  function size(bytes: number) {
    if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
    if (bytes >= 1024 ** 2) return `${Math.round(bytes / 1024 ** 2)} MB`;
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }
  const biggest = $derived(Math.max(1, ...(data ? [...data.shared.map((p) => p.size), ...data.instances.map((i) => i.size)] : [1])));

  async function clearLogs(id: string) {
    busy = true;
    try {
      const freed = await clearInstanceLogs(id);
      toast(t("{size} frei geworden.", { size: size(freed) }));
      load();
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busy = false;
    }
  }
</script>

{#if error}
  <div class="err">{error}</div>
{:else if !data}
  <p class="hint">{t("Rechnet …")}</p>
{:else}
  <div class="storage">
    <h3>{t("Instanzen")}</h3>
    {#each data.instances as i (i.id)}
      <div class="row-wrap">
        <button class="srow" aria-expanded={openId === i.id} onclick={() => (openId = openId === i.id ? null : i.id)}>
          <span class="name">{i.name}</span>
          <span class="bar"><span style="width:{(i.size / biggest) * 100}%"></span></span>
          <span class="num">{size(i.size)}</span>
        </button>
        {#if openId === i.id}
          <div class="parts">
            {#each i.parts as p (p.key)}
              <div class="part"><span>{t(LABELS[p.key] ?? p.key)}</span><span class="num">{size(p.size)}</span></div>
            {/each}
            <div class="actions">
              <button class="btn small" onclick={() => openInstanceFolder(i.id).catch((e) => toast(String(e), "bad"))}><Icon name="folder" size={14} /> {t("Ordner öffnen")}</button>
              {#if i.parts.some((p) => p.key === "logs")}
                <button class="btn small" disabled={busy} onclick={() => clearLogs(i.id)}><Icon name="trash" size={14} /> {t("Alte Logs löschen")}</button>
              {/if}
            </div>
          </div>
        {/if}
      </div>
    {/each}
    {#if data.shared.length}
      <h3>{t("Gemeinsam genutzt")}</h3>
      {#each data.shared as p (p.key)}
        <div class="srow static">
          <span class="name">{t(LABELS[p.key] ?? p.key)}</span>
          <span class="bar"><span style="width:{(p.size / biggest) * 100}%"></span></span>
          <span class="num">{size(p.size)}</span>
        </div>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .storage { display: flex; flex-direction: column; gap: 2px; }
  h3 { margin: var(--s3) 0 var(--s1); font-size: 13px; color: var(--text-dim); font-weight: 600; }
  h3:first-child { margin-top: 0; }
  .srow { display: grid; grid-template-columns: minmax(120px, 1.2fr) 2fr 72px; align-items: center; gap: var(--s3); padding: 7px 8px; border-radius: var(--radius-sm); text-align: left; width: 100%; }
  button.srow:hover, .srow[aria-expanded="true"] { background: var(--bg-hover); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
  .bar { height: 6px; border-radius: 3px; background: var(--bg-field); overflow: hidden; }
  .bar span { display: block; height: 100%; min-width: 2px; border-radius: 3px; background: var(--accent); }
  .static .bar span { background: var(--accent-soft, var(--accent)); opacity: 0.7; }
  .num { text-align: right; font-variant-numeric: tabular-nums; color: var(--text-dim); font-size: 13px; }
  .parts { margin: 2px 0 var(--s2) var(--s4); padding: var(--s2) var(--s3); border-left: 2px solid var(--border); display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .part { display: flex; justify-content: space-between; color: var(--text-dim); }
  .actions { display: flex; gap: var(--s2); margin-top: var(--s2); }
  .hint { color: var(--text-dim); margin: 0; }
</style>
