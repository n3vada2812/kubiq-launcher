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

<span class="logo" style="width:{size}px;height:{size}px;border-radius:{(size * 116) / 512}px">
  <svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
    <defs>
      <mask id={mask}>
        <rect width="512" height="512" fill="#fff" />
        <path d="M104 168 L256 256 L408 168 M256 256 L256 432" fill="none" stroke="#000" stroke-width="24" />
      </mask>
    </defs>
    <rect class="tile" width="512" height="512" rx="116" fill="#7a4cf0" />
    <path d="M256 80 L408 168 L408 344 L256 432 L104 344 L104 168 Z" fill="#ffffff" mask="url(#{mask})" />
  </svg>
</span>

<style>
  .logo { display: block; flex-shrink: 0; position: relative; }
  svg { display: block; position: relative; }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .logo {
    background: oklch(0.58 0.2 293 / 0.5);
    backdrop-filter: blur(10px) saturate(1.5);
    box-shadow: inset 0 0 0 1px oklch(1 0 0 / 0.22), inset 0 1px 0 oklch(1 0 0 / 0.35), 0 4px 14px oklch(0.4 0.2 293 / 0.35);
  }
  :global(html:is([data-theme="glass"], [data-theme="glass-light"])) .tile { fill: transparent; }
</style>
