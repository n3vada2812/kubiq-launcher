<script lang="ts">
  // The Kubiq logo inside the launcher: a round dark disc (same dark as the launcher) with the
  // block as three separate flat glass faces (top, left, right), slightly rounded, with a small
  // gap between them. Flat colors, no gradients, no glow. The app icon on the desktop
  // (src-tauri/icons/kubiq.svg) stays the solid purple tile.
  let { size = 24 }: { size?: number } = $props();

  // Each face is drawn a bit smaller around its own middle, which leaves the gaps; a stroke in
  // the same color with round joins rounds the corners. `opacity` on the whole path keeps fill
  // and stroke one even layer (no darker seams).
  const FACES = [
    { d: "M256 80 L408 168 L256 256 L104 168 Z", c: [256, 168], o: 0.95 }, // top
    { d: "M104 168 L256 256 L256 432 L104 344 Z", c: [180, 300], o: 0.62 }, // left
    { d: "M408 168 L408 344 L256 432 L256 256 Z", c: [332, 300], o: 0.36 }, // right
  ];
  const S = 0.76;
</script>

<svg class="logo" width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
  <circle cx="256" cy="256" r="252" class="disc" />
  <g transform="translate(256 262) scale(0.9) translate(-256 -256)">
    {#each FACES as f (f.d)}
      <path
        d={f.d}
        transform="translate({f.c[0]} {f.c[1]}) scale({S}) translate({-f.c[0]} {-f.c[1]})"
        fill="#ffffff"
        stroke="#ffffff"
        stroke-width="26"
        stroke-linejoin="round"
        opacity={f.o}
      />
    {/each}
  </g>
</svg>

<style>
  .logo { display: block; flex-shrink: 0; }
  .disc { fill: oklch(0.17 0.02 295); stroke: oklch(1 0 0 / 0.12); stroke-width: 8; }
  :global(html:is([data-theme="light"], [data-theme="glass-light"])) .disc { fill: oklch(0.22 0.03 295); stroke: none; }
</style>
