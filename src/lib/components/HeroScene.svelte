<script lang="ts">
  // Background for the Kubiq Client page when the player has no screenshot yet: an isometric
  // block landscape in Kubiq purple (own art, no Minecraft textures). Columns of blocks with
  // seeded heights, a few crystal blocks and some floating cubes. Flat colors, no gradients.
  // It drifts very slowly (only with animations on).

  // Small seeded random generator, so the landscape looks the same every time.
  function rng(seed: number) {
    let s = seed >>> 0;
    return () => {
      s = (s * 1664525 + 1013904223) >>> 0;
      return s / 2 ** 32;
    };
  }

  const N = 18; // grid size
  const W = 40; // block width on screen
  const r = rng(7);
  // Smooth hills: a few sine waves plus a little noise, higher towards the back.
  const cols: { x: number; y: number; h: number; crystal: boolean }[] = [];
  for (let gx = 0; gx < N; gx++) {
    for (let gy = 0; gy < N; gy++) {
      const wave = Math.sin(gx * 0.55) * 1.3 + Math.cos(gy * 0.45 + 1) * 1.2 + Math.sin((gx + gy) * 0.3) * 0.9;
      const h = Math.max(1, Math.round(2.6 + wave + r() * 0.8 - (gx + gy) * 0.04));
      cols.push({ x: gx, y: gy, h, crystal: r() < 0.035 });
    }
  }
  // Painter's order: back to front.
  cols.sort((a, b) => a.x + a.y - (b.x + b.y));

  // Isometric projection of a grid point at height z (in blocks).
  const px = (x: number, y: number) => (x - y) * (W / 2);
  const py = (x: number, y: number, z: number) => (x + y) * (W / 4) - z * (W / 2);
  const pt = (x: number, y: number, z: number) => `${px(x, y)},${py(x, y, z)}`;

  function prism(c: { x: number; y: number; h: number }) {
    const { x, y, h } = c;
    return {
      top: [pt(x, y, h), pt(x + 1, y, h), pt(x + 1, y + 1, h), pt(x, y + 1, h)].join(" "),
      left: [pt(x, y + 1, h), pt(x + 1, y + 1, h), pt(x + 1, y + 1, 0), pt(x, y + 1, 0)].join(" "),
      right: [pt(x + 1, y, h), pt(x + 1, y + 1, h), pt(x + 1, y + 1, 0), pt(x + 1, y, 0)].join(" "),
    };
  }
  // Top color by height: higher = lighter (OKLCH lightness steps, one hue).
  const topColor = (h: number) => `oklch(${0.42 + Math.min(h, 6) * 0.05} 0.15 289)`;

  const floaters = Array.from({ length: 7 }, (_, i) => ({
    x: -260 + i * 90 + r() * 40,
    y: -120 - r() * 90,
    s: 0.35 + r() * 0.45,
    d: r() * 6,
  }));
</script>

<svg viewBox="-520 -230 1040 560" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
  <rect x="-520" y="-230" width="1040" height="560" fill="oklch(0.14 0.02 292)" />
  <g class="land">
    {#each cols as c (c.x * 100 + c.y)}
      {@const p = prism(c)}
      <polygon points={p.left} fill="oklch(0.34 0.13 289)" />
      <polygon points={p.right} fill="oklch(0.26 0.1 289)" />
      <polygon points={p.top} fill={c.crystal ? "oklch(0.72 0.15 289)" : topColor(c.h)} stroke="oklch(0.2 0.05 292 / 0.5)" stroke-width="1" />
    {/each}
  </g>
  {#each floaters as f, i (i)}
    <g class="float" style:animation-delay="-{f.d}s" transform="translate({f.x} {f.y}) scale({f.s})">
      <polygon points="0,-20 20,-10 0,0 -20,-10" fill="oklch(0.72 0.13 289)" />
      <polygon points="-20,-10 0,0 0,22 -20,12" fill="oklch(0.52 0.19 289)" />
      <polygon points="20,-10 0,0 0,22 20,12" fill="oklch(0.38 0.15 289)" />
    </g>
  {/each}
</svg>

<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .land { transform: translateY(40px); }
  /* Slow drift + bobbing cubes, only when animations are on. */
  :global(html[data-motion="calm"]) .land { animation: drift 40s ease-in-out infinite alternate; }
  :global(html[data-motion="calm"]) .float { animation: bob 7s ease-in-out infinite; }
  @keyframes drift { from { transform: translate(-20px, 40px); } to { transform: translate(20px, 30px); } }
  @keyframes bob { 0%, 100% { translate: 0 0; } 50% { translate: 0 -10px; } }
  @media (prefers-reduced-motion: reduce) { .land, .float { animation: none !important; } }
</style>
