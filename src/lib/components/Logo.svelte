<script lang="ts" module>
  let next = 0;
</script>

<script lang="ts">
  // The Kubiq logo inside the launcher: a dark, see-through glass tile (rounded square, what is
  // behind shows through blurred) with the block as three separate, clearly rounded glass faces
  // (top, left, right). Each face: a light see-through fill and a thin bright rim, with a gap
  // between the faces. Flat colors, no gradients, no glow. The app icon on the desktop
  // (src-tauri/icons/kubiq.svg) stays the solid purple tile.
  let { size = 24 }: { size?: number } = $props();
  const uid = `kq-logo-${next++}`;

  // Each face is drawn smaller around its own middle (s) and then "inflated" by a thick round
  // stroke (R): that gives the soft round corners and leaves the gaps between the faces.
  const FACES = [
    { d: "M256 80 L408 168 L256 256 L104 168 Z", c: [256, 168], fill: 0.42, s: 0.74 }, // top: bigger, it is the face you look at
    { d: "M104 168 L256 256 L256 432 L104 344 Z", c: [180, 300], fill: 0.24, s: 0.6 }, // left
    { d: "M408 168 L408 344 L256 432 L256 256 Z", c: [332, 300], fill: 0.12, s: 0.6 }, // right
  ];
  const R = 74; // stroke width = corner roundness
  const RIM = 9;
  const tf = (c: number[], s: number) => `translate(${c[0]} ${c[1]}) scale(${s}) translate(${-c[0]} ${-c[1]})`;
</script>

<span class="logo" style="width:{size}px;height:{size}px;border-radius:{(size * 116) / 512}px">
  <svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
    <defs>
      {#each FACES as f, i (f.d)}
        <!-- rim = the rounded face a little bigger, minus the face itself -->
        <mask id="{uid}-{i}" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">
          <path d={f.d} transform={tf(f.c, f.s)} fill="#fff" stroke="#fff" stroke-width={R + RIM} stroke-linejoin="round" />
          <path d={f.d} transform={tf(f.c, f.s)} fill="#000" stroke="#000" stroke-width={R - RIM} stroke-linejoin="round" />
        </mask>
      {/each}
    </defs>
    <g transform="translate(256 262) scale(0.92) translate(-256 -256)">
      {#each FACES as f, i (f.d)}
        <path d={f.d} transform={tf(f.c, f.s)} fill="#fff" stroke="#fff" stroke-width={R} stroke-linejoin="round" opacity={f.fill} />
        <rect width="512" height="512" fill="#fff" opacity="0.85" mask="url(#{uid}-{i})" />
      {/each}
    </g>
  </svg>
</span>

<style>
  /* The tile is an element (not SVG) so it can blur what is behind it like real frosted glass. */
  .logo {
    display: block;
    flex-shrink: 0;
    background: oklch(0.17 0.02 295 / 0.38);
    backdrop-filter: blur(10px) saturate(1.4);
    box-shadow: inset 0 0 0 1px oklch(1 0 0 / 0.16), inset 0 1px 0 oklch(1 0 0 / 0.22);
  }
  svg { display: block; }
  /* Light themes: a darker tile, so the white glass faces still show. */
  :global(html:is([data-theme="light"], [data-theme="glass-light"])) .logo { background: oklch(0.25 0.04 295 / 0.75); }
</style>
