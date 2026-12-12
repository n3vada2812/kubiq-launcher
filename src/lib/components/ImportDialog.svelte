<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Importieren": a modpack file (.mrpack) or an instance from another launcher
  // (Modrinth App, Prism, CurseForge). The other launcher's files are only read and copied.
  import { onDestroy } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import {
    importExternalInstance,
    importModpack,
    listExternalInstances,
    loaderLabel,
    type ExternalInstance,
    type ImportProgressEvent,
    type Instance,
  } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { initialPath = null, onClose, onImported }: {
    /** Set when an .mrpack was dropped onto the window: import it right away. */
    initialPath?: string | null;
    onClose: () => void;
    onImported: (i: Instance) => void;
  } = $props();

  let found = $state<ExternalInstance[] | null>(null);
  let busy = $state<ImportProgressEvent | null>(null);
  let error = $state("");

  // Group by launcher, in a fixed order.
  const groups = $derived.by(() => {
    const map = new Map<string, ExternalInstance[]>();
    for (const e of found ?? []) map.set(e.source, [...(map.get(e.source) ?? []), e]);
    return [...map.entries()];
  });
  const percent = $derived(busy && busy.total > 0 ? Math.round((busy.done / busy.total) * 100) : null);

  const unlisten = listen<ImportProgressEvent>("import-progress", ({ payload }) => {
    if (busy) busy = payload;
  });
  onDestroy(() => unlisten.then((f) => f()));

  listExternalInstances().then((l) => (found = l)).catch(() => (found = []));

  async function run(task: () => Promise<Instance | null>) {
    error = "";
    busy = { stage: t("Starte Import …"), done: 0, total: 0 };
    try {
      const instance = await task();
      if (instance) onImported(instance);
    } catch (e) {
      error = String(e);
    } finally {
      busy = null;
    }
  }

  // svelte-ignore state_referenced_locally
  if (initialPath) run(() => importModpack(initialPath));

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && !busy) onClose();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} disabled={!!busy} onclick={onClose}></button>
  <div class="dialog">
    <div class="head">
      <h2>{t("Importieren")}</h2>
      <button class="icon-btn" aria-label={t("Schließen")} disabled={!!busy} onclick={onClose}><Icon name="close" /></button>
    </div>

    {#if busy}
      <div class="busy">
        <div class="stage">{busy.stage}{percent !== null ? t(" {done} von {total}", { done: busy.done, total: busy.total }) : ""}</div>
        <div class="bar"><div class="fill" class:indeterminate={percent === null} style="width: {percent ?? 30}%"></div></div>
        <p class="hint">{t("Große Modpacks dauern ein paar Minuten. Lass das hier einfach offen.")}</p>
      </div>
    {:else}
      {#if error}<div class="err-banner">{error}</div>{/if}

      <section>
        <div class="text">
          <h3>{t("Modpack-Datei")}</h3>
          <p class="hint">{t("Eine .mrpack-Datei von Modrinth oder von einem Freund. Du kannst sie auch einfach ins Fenster ziehen.")}</p>
        </div>
        <button class="btn primary" onclick={() => run(() => importModpack())}><Icon name="import" size={16} /> {t("Datei öffnen")}</button>
      </section>

      <div class="list-head">
        <h3>{t("Aus anderen Launchern")}</h3>
        <p class="hint">{t("Die Instanz wird kopiert, inklusive Welten. Im anderen Launcher bleibt alles, wie es ist.")}</p>
      </div>
      {#if found === null}
        <p class="hint">{t("Suche Instanzen …")}</p>
      {:else if found.length === 0}
        <p class="hint">{t("Keine gefunden. Kubiq sucht in der Modrinth App, Prism Launcher, MultiMC und CurseForge.")}</p>
      {:else}
        <div class="list">
          {#each groups as [source, list] (source)}
            <div class="source">{source}</div>
            {#each list as e (e.path)}
              <div class="row">
                <div class="info">
                  <div class="name">{e.name}</div>
                  <div class="meta">
                    {t("{v}{v2}, Minecraft {gameVersion}{v3}", { v: loaderLabel(e.loader), v2: e.loaderVersion ? ` ${e.loaderVersion}` : "", gameVersion: e.gameVersion, v3: e.modCount ? t(", {modCount} Mods", { modCount: e.modCount }) : "" })}
                  </div>
                </div>
                <button class="btn small" onclick={() => run(() => importExternalInstance(e.path))}>{t("Importieren")}</button>
              </div>
            {/each}
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 50; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog {
    position: relative;
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100dvh - 64px);
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
  }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 20px; }
  h3 { margin: 0 0 var(--s1); font-size: 15px; }
  .hint { margin: 0; color: var(--text-dim); font-size: 13px; }

  section { display: flex; align-items: center; justify-content: space-between; gap: var(--s4); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); }
  .list-head { margin-top: var(--s2); }
  .list { display: flex; flex-direction: column; gap: var(--s1); overflow-y: auto; min-height: 0; padding-right: var(--s1); }
  .source { font-size: 12px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.04em; margin: var(--s3) 0 var(--s1); }
  .source:first-child { margin-top: 0; }
  .row { display: flex; align-items: center; gap: var(--s3); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s2) var(--s3); }
  .info { flex: 1; min-width: 0; }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 12px; color: var(--text-dim); }

  .busy { display: flex; flex-direction: column; gap: var(--s2); padding: var(--s4) 0; }
  .stage { font-weight: 600; }
  .bar { height: 6px; background: var(--bg-field); border-radius: 3px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); transition: width 0.2s; }
  .fill.indeterminate { animation: slide 1.2s ease-in-out infinite; }
  @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(340%); } }
  .err-banner { background: rgb(239 83 80 / 0.1); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); white-space: pre-line; }
</style>
