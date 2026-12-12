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

  $effect(() => {
    void instance.id;
    tips = [];
    performanceTips(instance.id).then((t) => (tips = t)).catch(() => (tips = []));
  });

  async function install(t: PerfTip) {
    installing = t.projectId;
    error = "";
    try {
      await installMod(instance.id, t.projectId);
      tips = tips.filter((x) => x.projectId !== t.projectId);
      onInstalled();
    } catch (e) {
      error = String(e);
    } finally {
      installing = null;
    }
  }

  async function installAll() {
    for (const t of [...tips]) await install(t);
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
      <button class="btn small primary" disabled={!!installing || busy} onclick={installAll}>{t("Alle installieren")}</button>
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
          <button class="btn small" disabled={!!installing || busy} onclick={() => install(tip)}>
            {installing === tip.projectId ? t("Installiere …") : t("Installieren")}
          </button>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  .tips { border: 1px solid var(--accent); border-radius: var(--radius); background: rgb(122 76 240 / 0.07); padding: var(--s4); margin-bottom: var(--s4); display: flex; flex-direction: column; gap: var(--s3); }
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
