<script lang="ts">
  // "Deine Statistik": all instances together. Total time, sessions, the streak of days in a
  // row, which instances you play most (one series, purple bars, exact value as text beside each),
  // your servers and the hour milestones. Sessions only exist since 0.9.2; total play time is
  // older and comes from instance.json.
  import { t } from "$lib/i18n.svelte";
  import { allSessions, type Instance, type Session } from "$lib/api";
  import { dayKey, duration, MILESTONES, streak } from "$lib/playstats";
  import Icon from "./Icon.svelte";

  let { instances, onClose, onOpenInstance }: { instances: Instance[]; onClose: () => void; onOpenInstance: (i: Instance) => void } = $props();

  let byId = $state<Record<string, Session[]>>({});
  allSessions().then((m) => (byId = m)).catch(() => {});

  const all = $derived(Object.values(byId).flat());
  const total = $derived(instances.reduce((n, i) => n + (i.playtimeSecs ?? 0), 0));
  const ranked = $derived(instances.filter((i) => (i.playtimeSecs ?? 0) > 0).sort((a, b) => b.playtimeSecs - a.playtimeSecs).slice(0, 6));
  const top = $derived(ranked[0]?.playtimeSecs ?? 1);
  const servers = $derived.by(() => {
    const m = new Map<string, number>();
    for (const s of all) for (const h of s.servers ?? []) m.set(h, (m.get(h) ?? 0) + 1);
    return [...m].sort((a, b) => b[1] - a[1]).slice(0, 5);
  });
  const hours = $derived(total / 3600);
  const next = $derived(MILESTONES.find((h) => h > hours));
  const name = (i: Instance) => (i.managed ? "Kubiq Client" : i.name);
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Deine Statistik")}>
    <div class="head">
      <h2>{t("Deine Statistik")}</h2>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={onClose}><Icon name="close" size={18} /></button>
    </div>

    <div class="tiles">
      <div class="tile"><span>{t("Gesamte Spielzeit")}</span><b>{total ? duration(total) : "–"}</b></div>
      <div class="tile"><span>{t("Sitzungen")}</span><b>{all.length}</b></div>
      <div class="tile"><span>{t("Tage in Folge")}</span><b>{streak(all)}</b></div>
      <div class="tile"><span>{t("Aktive Tage")}</span><b>{new Set(all.map((s) => dayKey(new Date(s.start * 1000)))).size}</b></div>
    </div>

    {#if ranked.length}
      <h3>{t("Am meisten gespielt")}</h3>
      <div class="ranked">
        {#each ranked as i (i.id)}
          <button class="rank" onclick={() => { onClose(); onOpenInstance(i); }}>
            <span class="rname">{name(i)}</span>
            <span class="track"><span class="fill" style="width: {Math.max(2, (i.playtimeSecs / top) * 100)}%"></span></span>
            <span class="rval">{duration(i.playtimeSecs)}</span>
          </button>
        {/each}
      </div>
    {/if}

    <h3>{t("Meilensteine")}</h3>
    <div class="miles">
      {#each MILESTONES as h (h)}
        <span class="mile" class:done={hours >= h}>{#if hours >= h}<Icon name="check" size={13} />{/if}{t("{h} Std.", { h })}</span>
      {/each}
    </div>
    {#if next}<p class="dim">{t("Noch {left} bis {h} Stunden.", { left: duration((next - hours) * 3600), h: next })}</p>{/if}

    {#if servers.length}
      <h3>{t("Deine Server")}</h3>
      {#each servers as [host, n] (host)}
        <div class="srv"><span>{host}</span><span class="dim">{n === 1 ? t("1 Mal") : t("{n} Mal", { n })}</span></div>
      {/each}
    {/if}
    <p class="dim small">{t("Sitzungen, Serie und Server zählt Kubiq seit Version 0.9.2.")}</p>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; }
  .backdrop { position: absolute; inset: 0; background: var(--scrim, rgb(0 0 0 / 0.6)); border: 0; cursor: default; }
  .dialog { position: relative; width: min(620px, calc(100vw - 32px)); max-height: calc(100vh - 64px); overflow: auto; background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth-pop); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s2); }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 20px; }
  h3 { margin: var(--s3) 0 0; font-size: 15px; }
  .tiles { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--s2); margin-top: var(--s2); }
  .tile { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: var(--s2) var(--s3); display: flex; flex-direction: column; }
  .tile span { font-size: 12px; color: var(--text-dim); }
  .tile b { font-size: 19px; font-variant-numeric: tabular-nums; }
  .ranked { display: flex; flex-direction: column; gap: 2px; }
  .rank { display: grid; grid-template-columns: 150px 1fr 90px; gap: var(--s3); align-items: center; padding: 6px var(--s2); border-radius: var(--radius-sm); background: none; border: none; color: inherit; text-align: left; cursor: pointer; }
  .rank:hover { background: var(--bg-hover); }
  .rname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .track { height: 8px; background: var(--bg-hover); border-radius: 4px; overflow: hidden; }
  .fill { display: block; height: 100%; background: #9a76ff; border-radius: 4px; }
  :global(html[data-theme="light"]) .fill { background: #7a4cf0; }
  .rval { font-size: 13px; color: var(--text-dim); text-align: right; font-variant-numeric: tabular-nums; }
  .miles { display: flex; flex-wrap: wrap; gap: var(--s1); }
  .mile { display: inline-flex; align-items: center; gap: 4px; padding: 3px var(--s2); border-radius: 999px; font-size: 12px; background: var(--bg-hover); color: var(--text-faint); }
  .mile.done { background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--text); }
  .srv { display: flex; justify-content: space-between; font-size: 14px; }
  .dim { color: var(--text-dim); font-size: 13px; margin: 0; }
  .small { font-size: 12px; margin-top: var(--s3); color: var(--text-faint); }
</style>
