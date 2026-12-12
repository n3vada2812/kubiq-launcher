<script lang="ts">
  // Background art for the Kubiq Client page: the "Monolith" block from the logo, large, with
  // its three faces in three tones of Kubiq purple, and thin concentric hexagons around it.
  // Calm and brand-only (no Minecraft art); flat colors, no gradients.
  // The logo's hexagon: center 256/256, corners 152 units out.
  const hex = (r: number) => {
    const pts = [
      [0, -1], [0.866, -0.5], [0.866, 0.5], [0, 1], [-0.866, 0.5], [-0.866, -0.5],
    ];
    return pts.map(([x, y]) => `${256 + x * r},${256 + y * r}`).join(" ");
  };
  const rings = [190, 270, 360, 460, 570];
</script>

<svg viewBox="-700 -120 1600 760" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">
  <rect x="-700" y="-120" width="1600" height="760" fill="oklch(0.15 0.012 295)" />
  <g transform="translate(260 0) translate(256 256) scale(0.62) translate(-256 -256)">
    {#each rings as r, i (r)}
      <polygon points={hex(r)} fill="none" stroke="oklch(0.75 0.12 289 / {0.16 - i * 0.028})" stroke-width="2.4" />
    {/each}
    <g class="block">
      <!-- Top, left and right face: light, mid and dark purple. -->
      <polygon points="256,80 408,168 256,256 104,168" fill="oklch(0.64 0.13 289)" />
      <polygon points="104,168 256,256 256,432 104,344" fill="oklch(0.48 0.19 289)" />
      <polygon points="408,168 256,256 256,432 408,344" fill="oklch(0.36 0.15 289)" />
      <!-- The three thin cuts of the logo. -->
      <path d="M104 168 L256 256 L408 168 M256 256 L256 432" fill="none" stroke="oklch(0.15 0.012 295)" stroke-width="9" />
    </g>
  </g>
</svg>

<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .block { animation: float 8s ease-in-out infinite; }
  @keyframes float {
    0%, 100% { translate: 0 0; }
    50% { translate: 0 -8px; }
  }
</style>
