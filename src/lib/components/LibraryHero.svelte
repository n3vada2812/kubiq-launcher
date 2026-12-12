<script lang="ts">
  // Big "Weiterspielen" banner above the library: the instance played last, with its picture
  // (own cover or the update's island), and the next few recent ones as small buttons beside it.
  // One click on Play starts it, so the most common thing needs no searching in the grid.
  import { t } from "$lib/i18n.svelte";
  import { loaderLabel, type Instance } from "$lib/api";
  import { duration } from "$lib/playstats";
  import { loadCover } from "$lib/covers";
  import { dropFor } from "$lib/drops";
  import type { InstanceRun } from "$lib/game.svelte";
  import InstanceCover from "./InstanceCover.svelte";
  import Icon from "./Icon.svelte";

  let { recent, runs, onPlay, onStop, onOpen }: {
    /** Played instances, newest first; the first one is the big one. */
    recent: Instance[];
    runs: Record<string, InstanceRun>;
    onPlay: (i: Instance) => void;
    onStop: (i: Instance) => void;
    onOpen: (i: Instance) => void;
  } = $props();

  const main = $derived(recent[0]);
  const others = $derived(recent.slice(1, 4));
  const run = $derived(runs[main.id]);
  const drop = $derived(dropFor(main.gameVersion));

  let coverUrl = $state<string | null>(null);
  $effect(() => {
    const id = main.id;
    coverUrl = null;
    if (main.hasCover) loadCover(id).then((u) => { if (main.id === id) coverUrl = u; });
  });
</script>

<section class="hero">
  <button class="art" onclick={() => onOpen(main)} aria-label={t("„{name}“ öffnen", { name: main.name })}>
    {#if coverUrl}<img src={coverUrl} alt="" />{:else}<InstanceCover name={main.name} height="100%" variant="banner" gameVersion={main.gameVersion} />{/if}
  </button>
  <div class="info">
    <h2>{main.name}</h2>
    <p class="meta">
      Minecraft {main.gameVersion}{#if drop} · {drop.name}{/if} · {loaderLabel(main.loader)}
      {#if (main.playtimeSecs ?? 0) >= 60}<br />{t("{time} gespielt", { time: duration(main.playtimeSecs) })}{/if}
    </p>
    <div class="buttons">
      {#if run?.state === "running"}
        <button class="btn" onclick={() => onStop(main)}><Icon name="stop" size={16} /> {t("Beenden")}</button>
      {:else}
        <button class="btn primary big" disabled={run?.state === "preparing"} onclick={() => onPlay(main)}><Icon name="play" size={16} /> {run?.state === "preparing" ? t("Startet …") : t("Spielen")}</button>
      {/if}
      <button class="btn" onclick={() => onOpen(main)}>{t("Öffnen")}</button>
    </div>
  </div>
  {#if others.length}
    <div class="recent">
      {#each others as i (i.id)}
        <button class="mini" onclick={() => onOpen(i)} title={i.name}>
          <span class="mini-art"><InstanceCover name={i.name} height="100%" variant="tile" gameVersion={i.gameVersion} /></span>
          <span class="mini-text"><b>{i.name}</b><span>{i.gameVersion} · {loaderLabel(i.loader)}</span></span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .hero { display: grid; grid-template-columns: minmax(220px, 1.1fr) 1fr auto; gap: var(--s5); align-items: center; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius-lg, 18px); box-shadow: var(--depth); padding: var(--s4); margin-bottom: var(--s5); }
  .art { height: 170px; border-radius: var(--radius); overflow: hidden; padding: 0; border: none; background: var(--bg-opaque); cursor: pointer; display: block; }
  .art img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .info { min-width: 0; }
  h2 { margin: 0 0 var(--s1); font-size: 26px; letter-spacing: -0.01em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { margin: 0 0 var(--s4); color: var(--text-dim); font-size: 14px; }
  .buttons { display: flex; gap: var(--s2); }
  .btn.big { padding-inline: var(--s5); }
  .recent { display: flex; flex-direction: column; gap: var(--s2); width: 230px; }
  .mini { display: flex; align-items: center; gap: var(--s3); padding: 6px; border-radius: var(--radius-sm); background: none; border: none; text-align: left; color: inherit; cursor: pointer; }
  .mini:hover { background: var(--bg-hover); }
  .mini-art { width: 44px; height: 44px; border-radius: 8px; overflow: hidden; flex-shrink: 0; position: relative; }
  .mini-text { min-width: 0; display: flex; flex-direction: column; }
  .mini-text b { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mini-text span { font-size: 12px; color: var(--text-faint); }
  @media (max-width: 1000px) { .recent { display: none; } .hero { grid-template-columns: minmax(200px, 1fr) 1fr; } }
</style>
