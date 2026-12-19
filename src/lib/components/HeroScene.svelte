<script lang="ts">
  // Background for the Kubiq Client page when the player has no screenshot yet: Kubiq's block
  // world at night (scene.ts, also used on the website). Only the clouds move, very slowly and
  // only with animations on; the landscape itself stays still, so it costs nothing to show.
  import { buildScene, buildSky, MOON, SKY, VIEW } from "$lib/scene";

  const land = buildScene();
  const { stars, clouds, moon } = buildSky();
  const rect = ([x, y, w, h]: readonly [number, number, number, number]) => `M${x} ${y}h${w}v${h}h-${w}z`;
</script>

<div class="scene" style:background={SKY} aria-hidden="true">
  <svg viewBox="0 0 {VIEW.w} {VIEW.h}" preserveAspectRatio="xMidYMax slice">
    <path fill="#8f7fd0" d={stars.map(rect).join("")} />
    <path fill={MOON} d={rect(moon)} />
  </svg>
  <svg class="clouds" viewBox="0 0 {VIEW.w} {VIEW.h}" preserveAspectRatio="xMidYMax slice">
    <path fill="#2b1f52" d={clouds.map(rect).join("")} />
  </svg>
  <svg viewBox="0 0 {VIEW.w} {VIEW.h}" preserveAspectRatio="xMidYMax slice">
    {#each land as p, i (i)}<path d={p.d} fill={p.fill} />{/each}
  </svg>
</div>

<style>
  .scene { position: absolute; inset: 0; overflow: hidden; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  /* Own layer, so moving the clouds never redraws the landscape. */
  :global(html[data-motion="calm"]) .clouds { will-change: transform; animation: drift 60s ease-in-out infinite alternate; }
  @keyframes drift { from { transform: translateX(-24px); } to { transform: translateX(24px); } }
  @media (prefers-reduced-motion: reduce) { .clouds { animation: none !important; } }
</style>
