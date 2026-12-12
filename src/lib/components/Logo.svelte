<script lang="ts" module>
  let next = 0;
</script>

<script lang="ts">
  // The Kubiq logo "Monolith". Same drawing as src-tauri/icons/kubiq.svg (the app icon source).
  // In the glass themes the purple tile becomes frosted glass: see-through purple with blur,
  // a thin light edge, and the three cuts are real gaps you see the tile through. Still flat
  // colors, no gradients. The solid themes keep the solid purple tile.
  let { size = 24 }: { size?: number } = $props();
  const mask = `kubiq-logo-cuts-${next++}`;
</script>

<span class="logo" style="width:{size}px;height:{size}px;--r:{(size * 116) / 512}px;--r-glass:{size * 0.34}px;--glow:{Math.max(6, size * 0.35)}px">
  <svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
    <defs>
      <mask id={mask}>
        <rect width="512" height="512" fill="#fff" />
        <path d="M104 168 L256 256 L408 168 M256 256 L256 432" fill="none" stroke="#000" stroke-width="24" />
      </mask>
    </defs>
    <rect class="tile" width="512" height="512" rx="116" fill="#7a4cf0" />
    <!-- The block as three faces (top, left, right). Solid themes: all white, looks exactly like
         the one-piece silhouette. Glass themes: each face is frosted white at its own strength,
         so it reads as a glass cube; still flat colors, no gradients. -->
    <g mask="url(#{mask})">
      <path class="face top" d="M256 80 L408 168 L256 256 L104 168 Z" fill="#ffffff" />
      <path class="face left" d="M104 168 L256 256 L256 432 L104 344 Z" fill="#ffffff" />
      <path class="face right" d="M408 168 L408 344 L256 432 L256 256 Z" fill="#ffffff" />
      <path class="edge" d="M256 80 L408 168 L408 344 L256 432 L104 344 L104 168 Z" fill="none" stroke="#ffffff" stroke-width="10" stroke-linejoin="round" />
    </g>
  </svg>
</span>

<style>
  .logo { display: block; flex-shrink: 0; position: relative; border-radius: var(--r); }
  svg { display: block; position: relative; }
  /* Glass: rounder, mostly see-through, and it glows: a purple halo around the tile and a soft
     white shine on the cube (shadows and blur, no gradients). */
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .logo {
    border-radius: var(--r-glass);
    background: oklch(0.62 0.21 293 / 0.26);
    backdrop-filter: blur(12px) saturate(1.6);
    box-shadow:
      inset 0 0 0 1px oklch(1 0 0 / 0.28),
      inset 0 1px 0 oklch(1 0 0 / 0.45),
      0 0 var(--glow) oklch(0.62 0.24 293 / 0.75),
      0 0 calc(var(--glow) * 2.2) oklch(0.55 0.24 293 / 0.35);
  }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .tile { fill: transparent; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) svg { filter: drop-shadow(0 0 calc(var(--glow) * 0.35) oklch(1 0 0 / 0.55)); }
  .edge { opacity: 0; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .top { fill-opacity: 0.6; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .left { fill-opacity: 0.34; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .right { fill-opacity: 0.18; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .edge { opacity: 0.9; }
</style>
