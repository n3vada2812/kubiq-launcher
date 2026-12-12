<script lang="ts">
  // "Nothing here" message with a small block drawing, so empty pages don't look broken.
  // kind picks the drawing: "search" = magnifier over blocks, "box" = empty crate, "blocks" = loose blocks.
  import type { Snippet } from "svelte";

  let { title, text = "", kind = "blocks", children }: { title: string; text?: string; kind?: "search" | "box" | "blocks"; children?: Snippet } = $props();

  // One isometric cube at (x, y): top / left / right face, flat colors (no gradients).
  const cube = (x: number, y: number, s = 14) =>
    [
      `M${x} ${y - s}l${s * 0.87} ${s / 2}l${-s * 0.87} ${s / 2}l${-s * 0.87} ${-s / 2}z`,
      `M${x - s * 0.87} ${y - s / 2}l${s * 0.87} ${s / 2}v${s}l${-s * 0.87} ${-s / 2}z`,
      `M${x + s * 0.87} ${y - s / 2}l${-s * 0.87} ${s / 2}v${s}l${s * 0.87} ${-s / 2}z`,
    ] as const;
  const COLORS = ["#b39dff", "#6a54b8", "#4f3d8f"];
  const cubes = $derived(
    kind === "box" ? [cube(60, 44, 22)] : kind === "search" ? [cube(46, 50), cube(70, 50), cube(58, 36)] : [cube(36, 54), cube(62, 46), cube(86, 56, 10)],
  );
</script>

<div class="empty">
  <svg viewBox="0 0 120 84" aria-hidden="true">
    {#each cubes as c, i (i)}
      <path d={c[1]} fill={COLORS[1]} /><path d={c[2]} fill={COLORS[2]} /><path d={c[0]} fill={COLORS[0]} opacity={kind === "box" ? 0.35 : 1} />
    {/each}
    {#if kind === "search"}
      <circle cx="84" cy="30" r="12" fill="none" stroke="#d9ceff" stroke-width="4" />
      <path d="M93 39l10 10" stroke="#d9ceff" stroke-width="5" stroke-linecap="round" />
    {/if}
  </svg>
  <h2>{title}</h2>
  {#if text}<p>{text}</p>{/if}
  {@render children?.()}
</div>

<style>
  .empty { text-align: center; padding: var(--s6) var(--s4); color: var(--text-dim); }
  svg { width: 120px; height: 84px; }
  h2 { margin: var(--s3) 0 var(--s1); font-size: 17px; color: var(--text); }
  p { margin: 0 auto; max-width: 420px; font-size: 14px; }
  .empty :global(.btn) { margin-top: var(--s4); }
</style>
