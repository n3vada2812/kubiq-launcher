<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // One item in the library grid, Prism style: a square block-island icon (or the instance's own
  // picture) with the name below. Click = select (the side panel shows it), double-click or Enter = play.
  // Ctrl/Shift-click or the tick box = multi-select, like before.
  import type { Instance } from "$lib/api";
  import { loadCover } from "$lib/covers";
  import type { InstanceRun } from "$lib/game.svelte";
  import InstanceCover from "./InstanceCover.svelte";

  let {
    instance,
    run,
    selected = false,
    picked = false,
    selecting = false,
    fresh = false,
    coverVersion = 0,
    onSelect,
    onPlay,
    onPick,
  }: {
    instance: Instance;
    run: InstanceRun | undefined;
    /** Shown in the side panel. */
    selected?: boolean;
    /** Multi-select: is this one ticked / is anything ticked at all. */
    picked?: boolean;
    selecting?: boolean;
    /** Newly created: the island builds itself once. */
    fresh?: boolean;
    /** Bumped by the page when a cover picture changed, so the icon reloads it. */
    coverVersion?: number;
    onSelect: () => void;
    onPlay: () => void;
    onPick?: (shift: boolean) => void;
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

  // Own cover picture (if the instance has one); otherwise the generated block island.
  let coverUrl = $state<string | null>(null);
  $effect(() => {
    const id = instance.id;
    void coverVersion;
    if (!instance.hasCover) { coverUrl = null; return; }
    loadCover(id).then((url) => { if (instance.id === id) coverUrl = url; });
  });

  // Mod check as a short word on the icon (never a colored dot): "Fehler" in red, warnings as a number in orange.
  const check = $derived(instance.loader === "vanilla" ? null : instance.lastCheck);
  const flag = $derived(
    run?.state === "crashed" ? { tone: "bad", text: t("Absturz") }
    : !check ? null
    : check.errors > 0 ? { tone: "bad", text: t("Fehler") }
    : check.warnings > 0 ? { tone: "warn", text: String(check.warnings) }
    : null,
  );
  const percent = $derived(run && run.total > 0 ? Math.round((run.done / run.total) * 100) : null);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="item"
  class:selected
  class:picked
  role="button"
  tabindex="0"
  data-instance-id={instance.id}
  title={instance.name}
  aria-pressed={selected}
  onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); /* Shift-click picks a range, not page text */ }}
  onclick={(e) => {
    if ((e.target as HTMLElement).closest("input")) return;
    if (selecting || e.ctrlKey || e.shiftKey) onPick?.(e.shiftKey);
    else onSelect();
  }}
  ondblclick={(e) => { if (!selecting && !(e.target as HTMLElement).closest("input")) onPlay(); }}
  onkeydown={(e) => {
    if (e.key === "Enter") { e.preventDefault(); onPlay(); }
    else if (e.key === " ") { e.preventDefault(); onSelect(); }
  }}
>
  <div class="icon">
    {#if coverUrl}<img src={coverUrl} alt="" />{:else}<InstanceCover name={instance.name} height="100%" variant="icon" {built} gameVersion={instance.gameVersion} />{/if}
    {#if run?.state === "preparing"}
      <!-- While starting, the icon shows the progress as a ring. -->
      <span class="shade">
        <svg class="ring" class:spin={percent === null} viewBox="0 0 36 36" aria-hidden="true">
          <circle cx="18" cy="18" r="14" class="track" />
          <circle cx="18" cy="18" r="14" class="arc" pathLength="100" stroke-dasharray="{percent ?? 25} 100" />
        </svg>
      </span>
    {/if}
    {#if flag}<span class="flag {flag.tone}">{flag.text}</span>{/if}
  </div>
  <span class="name">{instance.name}</span>
  <input
    type="checkbox"
    class="pick"
    class:visible={selecting}
    aria-label={t("Auswählen")}
    title={t("Auswählen (Shift = Bereich)")}
    checked={picked}
    onclick={(e) => onPick?.(e.shiftKey) /* no preventDefault: the browser would then undo the tick after our update */}
  />
</div>

<style>
  .item {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s2);
    padding: var(--s4) var(--s2) var(--s3);
    border-radius: var(--radius-lg);
    text-align: center;
    cursor: pointer;
    outline: none;
  }
  .item:hover { background: var(--bg-hover); }
  .item.selected { background: var(--selected); }
  .item.picked { box-shadow: inset 0 0 0 2px var(--accent); }
  .item:focus-visible { box-shadow: inset 0 0 0 2px var(--accent-soft); }
  :global(html[data-motion="calm"]) .item:active { transform: scale(0.97); }
  :global(html[data-motion="calm"]) .item { transition: background-color 0.12s ease, transform 0.12s var(--ease-out, ease-out); }

  /* Concentric corners: item radius minus its padding. */
  .icon { position: relative; width: 92px; height: 92px; border-radius: 16px; overflow: hidden; box-shadow: var(--depth); flex: none; }
  .icon img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .name {
    max-width: 100%;
    font-size: 13px;
    font-weight: 600;
    line-height: 1.3;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    word-break: break-word;
  }
  .flag { position: absolute; right: 3px; bottom: 3px; padding: 1px 6px; border-radius: 6px; background: rgb(12 11 15 / 0.82); font-size: 10.5px; font-weight: 800; line-height: 1.4; } /* dark plate in both themes, so fixed light colors */
  .flag.bad { color: oklch(0.78 0.13 25); }
  .flag.warn { color: oklch(0.82 0.14 75); }

  .shade { position: absolute; inset: 0; display: grid; place-items: center; background: rgb(12 11 15 / 0.55); }
  .ring { width: 34px; height: 34px; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 4; }
  .ring .track { stroke: rgb(255 255 255 / 0.15); }
  .ring .arc { stroke: #fff; stroke-linecap: round; transition: stroke-dasharray 0.25s ease; }
  .ring.spin { animation: ring-spin 1s linear infinite; }
  @keyframes ring-spin { from { transform: rotate(-90deg); } to { transform: rotate(270deg); } }

  .pick { position: absolute; top: 6px; left: 6px; width: 16px; height: 16px; accent-color: var(--accent); cursor: pointer; opacity: 0; }
  .item:hover .pick, .pick.visible, .pick:focus-visible { opacity: 1; }
</style>
