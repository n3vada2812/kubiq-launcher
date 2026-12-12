<script lang="ts">
  // Tabs "Texturen" (resource packs) and "Shader": what lies in the instance's folder, which is
  // switched on, switch on/off, delete. The switching writes the game's own settings
  // (options.txt / iris.properties, see src-tauri/src/packs.rs), so it is locked while the game
  // runs: Minecraft would write its own list back when it closes.
  import { t } from "$lib/i18n.svelte";
  import { deletePack, formatBytes, listPacks, openPackFolder, setPackEnabled, type Instance, type PackEntry, type PackKind } from "$lib/api";
  import { ask } from "$lib/ask.svelte";
  import { toast } from "$lib/toast.svelte";
  import EmptyState from "./EmptyState.svelte";
  import Icon from "./Icon.svelte";

  let { instance, kind, busy, onBrowse }: { instance: Instance; kind: PackKind; busy: boolean; onBrowse: () => void } = $props();

  let packs = $state<PackEntry[]>([]);
  let loaded = $state(false);

  const shader = $derived(kind === "shader");
  // Shaders need a shader loader mod; without one the folder does nothing.
  const noLoader = $derived(shader && instance.loader === "vanilla");

  function load() {
    listPacks(instance.id, kind)
      .then((p) => (packs = p))
      .catch((e) => toast(String(e), "bad"))
      .finally(() => (loaded = true));
  }
  $effect(() => {
    void instance.id;
    void kind;
    loaded = false;
    load();
  });

  /** "Faithful 32x.zip" → "Faithful 32x" */
  const title = (file: string) => file.replace(/\.zip$/i, "");

  async function toggle(p: PackEntry) {
    try {
      await setPackEnabled(instance.id, kind, p.file, !p.enabled);
      load();
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  async function remove(p: PackEntry) {
    const ok = await ask({
      title: t("„{name}“ löschen?", { name: title(p.file) }),
      text: t("Die Datei wird aus der Instanz gelöscht."),
      items: [],
      yes: t("Löschen"),
      no: t("Abbrechen"),
    });
    if (!ok) return;
    try {
      await deletePack(instance.id, kind, p.file);
      load();
    } catch (e) {
      toast(String(e), "bad");
    }
  }
</script>

<div class="bar">
  <span class="count">
    {#if shader}{packs.length === 1 ? t("1 Shader") : t("{n} Shader", { n: packs.length })}
    {:else}{packs.length === 1 ? t("1 Texturenpaket") : t("{n} Texturenpakete", { n: packs.length })}{/if}
  </span>
  <div class="actions">
    <button class="btn small" onclick={() => openPackFolder(instance.id, kind).catch((e) => toast(String(e), "bad"))}><Icon name="folder" size={15} /> {t("Ordner öffnen")}</button>
    <button class="btn small primary" onclick={onBrowse}><Icon name="plus" size={15} /> {shader ? t("Shader finden") : t("Texturen finden")}</button>
  </div>
</div>

{#if noLoader}
  <p class="hint"><Icon name="alert" size={15} /> {t("Shader brauchen Iris (Fabric/Quilt) oder Oculus (Forge). In einer Vanilla-Instanz tun sie nichts.")}</p>
{:else if busy && packs.length}
  <p class="hint"><Icon name="alert" size={15} /> {t("Während das Spiel läuft, schaltest du Pakete im Spiel selbst um. Hier geht es wieder, wenn es geschlossen ist.")}</p>
{/if}

{#if loaded && !packs.length}
  <EmptyState
    kind="box"
    title={shader ? t("Noch keine Shader") : t("Noch keine Texturenpakete")}
    text={shader ? t("Shader lassen Licht, Schatten und Wasser richtig gut aussehen. Such dir einen in Entdecken aus.") : t("Texturenpakete ändern, wie Blöcke und Gegenstände aussehen. Such dir eins in Entdecken aus.")}
  />
{:else}
  <div class="list stagger">
    {#each packs as p (p.file)}
      <div class="row" class:off={!p.enabled}>
        <span class="icon">
          {#if p.icon}<img src={p.icon} alt="" />{:else}<Icon name={shader ? "sun" : "layers"} size={20} />{/if}
        </span>
        <div class="text">
          <span class="name" title={p.file}>{title(p.file)}</span>
          <span class="sub">{p.description ?? ""}{p.description ? " · " : ""}{formatBytes(p.size)}</span>
        </div>
        <button class="icon-btn" title={t("Löschen")} aria-label={t("Löschen")} disabled={busy} onclick={() => remove(p)}><Icon name="trash" size={16} /></button>
        <label class="switch" title={p.enabled ? t("Ausschalten") : t("Einschalten")}>
          <input type="checkbox" checked={p.enabled} disabled={busy || noLoader} onchange={() => toggle(p)} />
          <span></span>
        </label>
      </div>
    {/each}
  </div>
  {#if shader && packs.length > 1}<p class="note">{t("Es läuft immer nur ein Shader. Einen einschalten schaltet den anderen aus.")}</p>{/if}
{/if}

<style>
  .bar { display: flex; align-items: center; justify-content: space-between; margin-bottom: var(--s3); min-height: 36px; gap: var(--s3); }
  .actions { display: flex; gap: var(--s2); }
  .count { color: var(--text-dim); font-size: 13px; }
  .hint { display: flex; align-items: center; gap: var(--s2); background: var(--bg-tint); border-radius: var(--radius-sm); padding: var(--s2) var(--s3); font-size: 13px; color: var(--text-dim); margin: 0 0 var(--s3); }
  .list { display: flex; flex-direction: column; gap: var(--s2); }
  .row { display: flex; align-items: center; gap: var(--s3); background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); padding: var(--s2) var(--s3); }
  .row.off .icon, .row.off .text { opacity: 0.6; }
  .icon { width: 40px; height: 40px; border-radius: var(--radius-sm); background: var(--bg-opaque); display: grid; place-items: center; overflow: hidden; flex-shrink: 0; color: var(--text-dim); }
  .icon img { width: 100%; height: 100%; object-fit: cover; image-rendering: pixelated; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub { font-size: 12px; color: var(--text-faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .icon-btn { background: none; border: none; color: var(--text-faint); padding: 6px; border-radius: var(--radius-sm); cursor: pointer; display: grid; place-items: center; }
  .icon-btn:hover:not(:disabled) { background: var(--bg-hover); color: var(--danger); }
  .note { font-size: 13px; color: var(--text-dim); margin-top: var(--s3); }
  .switch { position: relative; width: 36px; height: 20px; flex-shrink: 0; cursor: pointer; }
  .switch input { opacity: 0; width: 0; height: 0; position: absolute; }
  .switch span { position: absolute; inset: 0; background: var(--bg-active); border-radius: 999px; transition: background 0.15s; }
  .switch span::after { content: ""; position: absolute; width: 14px; height: 14px; left: 3px; top: 3px; background: white; border-radius: 50%; transition: transform 0.15s var(--ease-out, ease); }
  .switch input:checked + span { background: var(--accent); }
  .switch input:checked + span::after { transform: translateX(16px); }
  .switch input:disabled + span { opacity: 0.5; cursor: not-allowed; }
  .switch input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
