<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // One square tile in the library grid: the cover fills the whole tile, name + facts sit on a
  // dark strip at the bottom with the Play button next to them.
  import { loaderLabel, pickInstanceCover, playtime, timeAgo, removeInstanceCover, shortLoaderVersion, type Instance } from "$lib/api";
  import { forgetCover, loadCover } from "$lib/covers";
  import { blur } from "svelte/transition";
  import { toast } from "$lib/toast.svelte";
  import type { InstanceRun } from "$lib/game.svelte";
  import Icon from "./Icon.svelte";
  import GoArrow from "./GoArrow.svelte";
  import InstanceCover from "./InstanceCover.svelte";
  import { dropFor } from "$lib/drops";

  let {
    instance,
    run,
    onPlay,
    onStop,
    onShowLog,
    onShowCrash,
    onOpenFolder,
    onDelete,
    onDuplicate,
    onMoveToFolder,
    onOpen,
    updates = 0,
    picked = false,
    selecting = false,
    onPick,
    fresh = false,
  }: {
    instance: Instance;
    run: InstanceRun | undefined;
    onPlay: () => void;
    onStop: () => void;
    onShowLog: () => void;
    onShowCrash: () => void;
    onOpenFolder: () => void;
    onDelete: () => void;
    /** Copy the whole instance (to try mods without risking it). */
    onDuplicate: () => void;
    /** "In Ordner …": put the tile into a library folder. */
    onMoveToFolder: () => void;
    onOpen: () => void;
    /** Number of mod updates found in the background (0 = no hint). */
    updates?: number;
    /** Mehrfachauswahl: is this card ticked / is anything ticked at all. */
    picked?: boolean;
    selecting?: boolean;
    onPick?: (shift: boolean) => void;
    /** Newly created: the island builds itself once. */
    fresh?: boolean;
  } = $props();

  // Island build-up for a new instance: 0 → 1 in small steps (only with animations on).
  let built = $state(1);
  $effect(() => {
    if (!fresh || document.documentElement.dataset.motion !== "calm") return;
    built = 0;
    const timer = setInterval(() => {
      built = Math.min(1, built + 0.06);
      if (built >= 1) clearInterval(timer);
    }, 45);
    return () => clearInterval(timer);
  });

  let menuOpen = $state(false);

  // Own cover picture (if the instance has one); otherwise the generated block island.
  let coverUrl = $state<string | null>(null);
  $effect(() => {
    const id = instance.id;
    if (!instance.hasCover) { coverUrl = null; return; }
    loadCover(id).then((url) => { if (instance.id === id) coverUrl = url; });
  });

  async function changeCover() {
    menuOpen = false;
    try {
      if (await pickInstanceCover(instance.id)) {
        forgetCover(instance.id);
        coverUrl = await loadCover(instance.id);
        toast(t("Neues Bild für „{name}“.", { name: instance.name }));
      }
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  async function resetCover() {
    menuOpen = false;
    await removeInstanceCover(instance.id).catch(() => {});
    forgetCover(instance.id);
    coverUrl = null;
  }

  // Colored stripe from the last mod check: red = won't start, orange = might cause trouble.
  const check = $derived(instance.loader === "vanilla" ? null : instance.lastCheck);
  const checkTone = $derived(!check ? null : check.errors > 0 ? "bad" : check.warnings > 0 ? "warn" : "ok");
  const checkText = $derived(
    !check ? "" : check.errors > 0 ? t("Mod-Check: {errors} Fehler", { errors: check.errors }) : check.warnings > 0 ? t("Mod-Check: {warnings} {v}", { warnings: check.warnings, v: check.warnings === 1 ? t("Warnung") : t("Warnungen") }) : t("Mod-Check: Alles passt"),
  );

  const busy = $derived(run?.state === "preparing" || run?.state === "running");
  const percent = $derived(run && run.total > 0 ? Math.round((run.done / run.total) * 100) : null);

  const ago = (seconds: number | null) => timeAgo(seconds);
</script>

<!-- Clicking anywhere on the tile opens the instance with its mods (like Modrinth/CurseForge).
     Clicks on the tile's own buttons (Play, menu, …) are left to those buttons.
     While something is ticked (or with Ctrl held), a click ticks the tile instead of opening it. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="card"
  data-instance-id={instance.id}
  class:menu-open={menuOpen}
  class:picked
  onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); /* Shift-click picks a range, not page text */ }}
  onclick={(e) => {
    if ((e.target as HTMLElement).closest("button, input, label, a")) return;
    if (selecting || e.ctrlKey) onPick?.(e.shiftKey);
    else onOpen();
  }}
>
  <div class="art">
    {#if coverUrl}<img src={coverUrl} alt="" />{:else}<InstanceCover name={instance.name} height="100%" variant="tile" {built} gameVersion={instance.gameVersion} />{/if}
  </div>

  <input
    type="checkbox"
    class="pick"
    class:visible={selecting}
    aria-label={t("Auswählen")}
    title={t("Auswählen (Shift = Bereich)")}
    checked={picked}
    onclick={(e) => onPick?.(e.shiftKey) /* no preventDefault: the browser would then undo the tick after our update */}
  />
  {#if run?.state === "running"}
    <span class="pill"><i></i>{t("Im Spiel")}</span>
  {:else if run?.state === "crashed"}
    <button class="pill bad" onclick={onShowCrash}><Icon name="alert" size={14} /> {t("Abgestürzt: Warum?")} <GoArrow size={12} /></button>
  {:else if run?.state === "failed"}
    <span class="pill bad"><Icon name="alert" size={14} /> {t("Fehler")}</span>
  {/if}

  <!-- The menu lives outside the cover, so it can hang over the next tile. -->
  <div class="menu-wrap">
    <button class="more" onclick={() => (menuOpen = !menuOpen)} aria-label={t("Mehr Aktionen")}><Icon name="more" /></button>
    {#if menuOpen}
      <!-- Clicking anywhere outside closes the menu. -->
      <button class="backdrop" aria-label={t("Menü schließen")} onclick={() => (menuOpen = false)}></button>
      <div class="menu">
        <button onclick={() => { menuOpen = false; onShowLog(); }}><Icon name="log" size={16} /> {t("Log anzeigen")}</button>
        <button onclick={() => { menuOpen = false; onOpenFolder(); }}><Icon name="folder" size={16} /> {t("Ordner öffnen")}</button>
        <button onclick={() => { menuOpen = false; onDuplicate(); }}><Icon name="copy" size={16} /> {t("Duplizieren")}</button>
        <button onclick={() => { menuOpen = false; onMoveToFolder(); }}><Icon name="folder" size={16} /> {t("In Ordner …")}</button>
        <button onclick={changeCover}><Icon name="import" size={16} /> {t("Bild ändern …")}</button>
        {#if coverUrl}<button onclick={resetCover}><Icon name="undo" size={16} /> {t("Standardbild")}</button>{/if}
        <div class="sep"></div>
        <button class="danger" disabled={busy} onclick={() => { menuOpen = false; onDelete(); }}><Icon name="trash" size={16} /> {t("Löschen")}</button>
      </div>
    {/if}
  </div>

  <!-- Dark caption strip at the bottom: readable on every cover color. -->
  <div class="caption">
    {#if checkTone}<span class="stripe {checkTone}" title={checkText} aria-label={checkText}></span>{/if}
    <div class="row">
      <div class="info">
        <button class="name" title={instance.name} onclick={onOpen}>{instance.name}</button>
        <div class="meta">
          <span title={instance.loaderVersion ?? ""}>
            {loaderLabel(instance.loader)}{instance.loaderVersion ? ` ${shortLoaderVersion(instance)}` : ""}
          </span>
          <span class="sep-dot"></span>
          <span title={dropFor(instance.gameVersion)?.name ?? ""}>{instance.gameVersion}</span>
          {#if instance.loader !== "vanilla"}
            <span class="sep-dot"></span>
            <span>{instance.modCount} {instance.modCount === 1 ? t("Mod") : t("Mods")}</span>
          {/if}
        </div>
        <!-- Last played + total play time, e.g. "Gestern · 12 Std gespielt". -->
        <div class="played">{ago(instance.lastPlayed)}{#if playtime(instance.playtimeSecs ?? 0)} · {playtime(instance.playtimeSecs ?? 0)}{/if}</div>
        {#if updates > 0}
          <!-- Opens the instance; its mods tab shows the updates and "Alle aktualisieren". -->
          <button class="upd" onclick={onOpen}><Icon name="download" size={12} /> {updates === 1 ? t("1 Mod-Update") : t("{n} Mod-Updates", { n: updates })}</button>
        {/if}
      </div>
      <!-- While the game runs, the play button becomes the stop button: never a second start. -->
      <button
        class="play"
        class:running={run?.state === "running"}
        disabled={run?.state === "preparing"}
        onclick={run?.state === "running" ? onStop : onPlay}
        aria-label={run?.state === "running" ? t("Im Spiel. Klicken zum Beenden") : t("Spielen")}
        title={run?.state === "running" ? t("Im Spiel. Klicken zum Beenden") : run?.state === "preparing" ? run.stage : t("Spielen")}
      >
        {#if run?.state === "preparing"}
          <!-- While starting, the button itself shows the progress as a ring. -->
          <svg class="ring" class:spin={percent === null} viewBox="0 0 36 36" aria-hidden="true" transition:blur={{ amount: 4, duration: 180 }}>
            <circle cx="18" cy="18" r="14" class="track" />
            <circle cx="18" cy="18" r="14" class="arc" pathLength="100" stroke-dasharray="{percent ?? 25} 100" />
          </svg>
        {:else if run?.state === "running"}
          <span class="swap" transition:blur={{ amount: 4, duration: 180 }}><Icon name="stop" size={18} /></span>
        {:else}
          <span class="swap" transition:blur={{ amount: 4, duration: 180 }}><Icon name="play" size={20} /></span>
        {/if}
      </button>
    </div>

    {#if run?.state === "preparing"}
      <div class="progress">
        <div class="stage">{run.stage}{percent !== null ? ` · ${percent} %` : ""}</div>
        <div class="bar"><div class="fill" class:indeterminate={percent === null} style="width: {percent ?? 30}%"></div></div>
      </div>
    {:else if run?.state === "failed" && run.message}
      <div class="error" title={run.message}>{run.message}</div>
    {/if}
  </div>
</div>

<style>
  .card {
    position: relative;
    aspect-ratio: 1 / 1;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .card:hover { border-color: var(--border-strong); }
  .card.picked { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .card.menu-open { z-index: 5; }
  /* The art is clipped to the rounded corners; the card itself is not, so the menu can overflow. */
  .art { position: absolute; inset: 0; border-radius: inherit; overflow: hidden; background: var(--bg-card); box-shadow: var(--depth); }
  .art img { width: 100%; height: 100%; object-fit: cover; display: block; }
  /* Mod-check verdict along the top edge of the caption. Only these three colors, as everywhere. */
  .stripe { position: absolute; left: 0; right: 0; top: 0; height: 3px; }
  .stripe.ok { background: var(--ok); }
  .stripe.warn { background: var(--warn); }
  .stripe.bad { background: var(--danger); }
  /* "Ruhig" animations: the tile lifts a little under the mouse. */
  :global(html[data-motion="calm"]) .card { transition: transform 0.15s ease, border-color 0.12s ease; }

  /* Tick box top-left; the "Läuft" pill moves right of it when both show. */
  .pick { position: absolute; top: var(--s3); left: var(--s3); z-index: 3; width: 18px; height: 18px; accent-color: var(--accent); cursor: pointer; opacity: 0; }
  .card:hover .pick, .pick.visible, .pick:focus-visible { opacity: 1; }

  /* Small dark label on the cover, readable on every cover color. */
  .pill {
    position: absolute;
    top: var(--s2);
    left: 38px;
    z-index: 2;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px var(--s2);
    border-radius: var(--radius-sm);
    background: rgb(12 11 15 / 0.75);
    color: #fff; /* on the picture, also in the light design */
    font-size: 12px;
    font-weight: 600;
  }
  .pill i { width: 7px; height: 7px; border-radius: 50%; background: var(--accent-soft); }
  .pill.bad { color: #ff8a80; }
  button.pill:hover { text-decoration: underline; }

  .menu-wrap { position: absolute; top: var(--s2); right: var(--s2); z-index: 4; }
  .more {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-sm);
    background: rgb(12 11 15 / 0.55);
    color: #fff;
    opacity: 0;
  }
  .card:hover .more, .card.menu-open .more, .more:focus-visible { opacity: 1; }
  .more:hover { background: rgb(12 11 15 / 0.85); }

  .caption {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 2;
    padding: var(--s3) var(--s3) var(--s3) var(--s4);
    background: var(--caption-bg);
    border-radius: 0 0 calc(var(--radius) - 1px) calc(var(--radius) - 1px);
  }
  .row { display: flex; align-items: center; gap: var(--s3); }
  .info { flex: 1; min-width: 0; }
  .name {
    display: block;
    max-width: 100%;
    padding: 0;
    text-align: left;
    font-weight: 700;
    font-size: 16px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name:hover { text-decoration: underline; }
  .meta { display: flex; gap: 6px; align-items: center; margin-top: 2px; color: var(--text-dim); font-size: 12.5px; white-space: nowrap; overflow: hidden; }
  .sep-dot { width: 3px; height: 3px; border-radius: 50%; background: var(--text-faint); flex-shrink: 0; }
  .played { margin-top: 1px; font-size: 12px; color: var(--text-faint); }
  .upd { display: inline-flex; align-items: center; gap: 4px; margin-top: 4px; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-tint); color: var(--accent-soft); font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  .upd:hover { color: var(--text); }

  .play {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--accent);
    color: var(--accent-text);
  }
  /* Play icon and progress ring sit in the same cell, so they cross-fade instead of jumping. */
  .play { display: grid; place-items: center; }
  .play > :global(*) { grid-area: 1 / 1; }
  .swap { display: grid; place-items: center; }
  .play:hover:not(:disabled) { background: var(--accent-hover); }
  .play.running { background: var(--bg-active); color: var(--text); }
  .play.running:hover { background: oklch(0.45 0.15 25); color: #fff; }
  .play:has(.ring) { opacity: 1; background: var(--bg-active); }
  .ring { width: 30px; height: 30px; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 4; }
  .ring .track { stroke: rgb(255 255 255 / 0.12); }
  .ring .arc { stroke: var(--accent-soft); stroke-linecap: round; transition: stroke-dasharray 0.25s ease; }
  /* Unknown length (no percent yet): a short arc turns – a loading indicator, so it always moves. */
  .ring.spin { animation: ring-spin 1s linear infinite; }
  @keyframes ring-spin { from { transform: rotate(-90deg); } to { transform: rotate(270deg); } }

  .progress { display: flex; flex-direction: column; gap: 6px; margin-top: var(--s2); }
  .stage { font-size: 12px; color: var(--text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bar { height: 4px; background: var(--bg-active); border-radius: 2px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); }
  .fill.indeterminate { animation: slide 1.2s ease-in-out infinite; }
  @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(350%); } }

  .error {
    margin-top: var(--s2);
    font-size: 12px;
    color: var(--danger);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .backdrop { position: fixed; inset: 0; z-index: 9; cursor: default; }
  .menu {
    position: absolute;
    right: 0;
    top: 36px;
    z-index: 10;
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s1);
    min-width: 190px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.4);
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    text-align: left;
    padding: var(--s2) var(--s3);
    border-radius: var(--radius-sm);
    white-space: nowrap;
    color: var(--text-dim);
  }
  .menu button:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
  .menu .danger, .menu .danger:hover:not(:disabled) { color: var(--danger); }
  .sep { height: 1px; background: var(--border); margin: var(--s1) 0; }
</style>
