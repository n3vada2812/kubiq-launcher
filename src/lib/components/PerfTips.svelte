<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Performance advisor: proven "free FPS" mods that are missing in this instance and exist
  // for its version. One click installs (incl. what they need). Logic: src-tauri/src/perf.rs
  import { installMod, performanceTips, type Instance, type PerfTip } from "$lib/api";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";

  let { instance, busy, onInstalled }: { instance: Instance; busy: boolean; onInstalled: () => void } = $props();

  let tips = $state<PerfTip[]>([]);
  let hidden = $state(false);
  let installing = $state<string | null>(null);
  let error = $state("");
  // "Alle installieren": done / total while it runs.
  let allProgress = $state<{ done: number; total: number } | null>(null);

  // Only a different instance loads the tips again. The parent hands over a fresh instance
  // object after every change; reacting to that emptied and refilled the list (flicker).
  const id = $derived(instance.id);
  $effect(() => {
    const current = id;
    tips = [];
    performanceTips(current).then((t) => { if (current === id) tips = t; }).catch(() => (tips = []));
  });

  /** Installs one tip. `quiet`: don't reload the instance yet (Alle installieren does it once). */
  async function install(t: PerfTip, quiet = false): Promise<boolean> {
    installing = t.projectId;
    error = "";
    try {
      await installMod(instance.id, t.projectId);
      tips = tips.filter((x) => x.projectId !== t.projectId);
      if (!quiet) onInstalled();
      return true;
    } catch (e) {
      error = String(e);
      return false;
    } finally {
      installing = null;
    }
  }

  async function installAll() {
    const list = [...tips];
    allProgress = { done: 0, total: list.length };
    for (const t of list) {
      await install(t, true);
      allProgress = { done: allProgress.done + 1, total: list.length };
    }
    allProgress = null;
    onInstalled(); // one reload at the end, not one per mod
  }
</script>

{#if tips.length && !hidden}
  <section class="tips">
    <div class="head">
      <span class="badge"><Icon name="bolt" size={20} /></span>
      <div class="text">
        <h3>{t("Mehr FPS holen")}</h3>
        <p>{t("Diese bewährten Mods fehlen noch und passen zu {gameVersion}.", { gameVersion: instance.gameVersion })}</p>
      </div>
      <button class="btn small primary" disabled={!!installing || busy || !!allProgress} onclick={installAll}>
        {allProgress ? t("Installiere {done} von {total} …", { done: Math.min(allProgress.done + 1, allProgress.total), total: allProgress.total }) : t("Alle installieren")}
      </button>
      <button class="icon-btn" aria-label={t("Ausblenden")} title={t("Ausblenden")} onclick={() => (hidden = true)}><Icon name="close" size={16} /></button>
    </div>
    {#if error}<div class="err">{error}</div>{/if}
    <div class="list">
      {#each tips as tip (tip.projectId)}
        <div class="tip">
          <ModIcon url={tip.iconUrl} title={tip.title} size={36} />
          <div class="info">
            <b>{tip.title}</b>
            <span>{tip.why}</span>
          </div>
          <button class="btn small" disabled={!!installing || busy || !!allProgress} onclick={() => install(tip)}>
            {installing === tip.projectId ? t("Installiere …") : t("Installieren")}
          </button>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  /* Tint + icon color, no colored border (design rule). */
  .tips { border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg-tint); padding: var(--s4); margin-bottom: var(--s4); display: flex; flex-direction: column; gap: var(--s3); }
  .head { display: flex; gap: var(--s3); align-items: center; }
  .badge { width: 40px; height: 40px; flex-shrink: 0; border-radius: var(--radius); background: var(--accent); color: #fff; display: grid; place-items: center; }
  .text { flex: 1; }
  h3 { margin: 0; font-size: 16px; }
  p { margin: 0; color: var(--text-dim); font-size: 13px; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: var(--s2); }
  .tip { display: flex; gap: var(--s3); align-items: center; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s2) var(--s3); }
  .info { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .info span { font-size: 12px; color: var(--text-dim); }
  .err { background: rgb(239 83 80 / 0.12); color: #ff8a80; padding: var(--s2) var(--s3); border-radius: var(--radius); font-size: 13px; }
</style>
