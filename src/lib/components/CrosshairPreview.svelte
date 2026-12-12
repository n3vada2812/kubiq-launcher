<script lang="ts">
  // Draws a crosshair design the same way the Kubiq Client does (Crosshair.java), on a 41×41
  // pixel grid, scaled up crisp. Background: a calm sky/grass split so light and dark designs
  // both show.
  import type { CrosshairDesign } from "$lib/api";
  import { cssColor } from "$lib/crosshairs";

  let { design, size = 96 }: { design: CrosshairDesign; size?: number } = $props();

  type R = [number, number, number, number];
  const rects = $derived.by(() => {
    const cx = 20, cy = 20;
    const t = Math.round(design.thickness), len = Math.round(design.size), gp = Math.round(design.gap);
    const c0x = cx - Math.floor(t / 2), c0y = cy - Math.floor(t / 2);
    const out: R[] = [];
    const s = design.style;
    if (s.startsWith("cross") || s === "t") {
      out.push([c0x - gp - len, c0y, c0x - gp, c0y + t]);
      out.push([c0x + t + gp, c0y, c0x + t + gp + len, c0y + t]);
      out.push([c0x, c0y + t + gp, c0x + t, c0y + t + gp + len]);
      if (s !== "t") out.push([c0x, c0y - gp - len, c0x + t, c0y - gp]);
    }
    if (s.endsWith("dot")) {
      const d = Math.max(2, t);
      const x0 = cx - Math.floor(d / 2), y0 = cy - Math.floor(d / 2);
      out.push([x0, y0, x0 + d, y0 + d]);
    }
    return out;
  });
  const ring = $derived(design.style.startsWith("circle") ? Math.round(design.gap) + Math.floor(Math.round(design.size) / 2) + 2 : 0);
</script>

<svg viewBox="0 0 41 41" width={size} height={size} shape-rendering="crispEdges" aria-hidden="true">
  <rect width="41" height="24" fill="oklch(0.62 0.08 240)" />
  <rect y="24" width="41" height="17" fill="oklch(0.5 0.09 140)" />
  {#if ring}
    {#if design.outline}<rect x={20 - ring - 0.5} y={20 - ring - 0.5} width={2 * ring + 1} height={2 * ring + 1} rx={ring} fill="none" stroke="rgba(0,0,0,0.7)" stroke-width="2" />{/if}
    <rect x={20 - ring + 0.5} y={20 - ring + 0.5} width={2 * ring - 1} height={2 * ring - 1} rx={ring - 0.5} fill="none" stroke={cssColor(design.color)} stroke-width="1" />
  {/if}
  {#if design.outline}
    {#each rects as [x0, y0, x1, y1], i (i)}<rect x={x0 - 1} y={y0 - 1} width={x1 - x0 + 2} height={y1 - y0 + 2} fill="rgba(0,0,0,0.7)" />{/each}
  {/if}
  {#each rects as [x0, y0, x1, y1], i (i)}<rect x={x0} y={y0} width={x1 - x0} height={y1 - y0} fill={cssColor(design.color)} />{/each}
</svg>

<style>
  svg { display: block; border-radius: 10px; image-rendering: pixelated; }
</style>
