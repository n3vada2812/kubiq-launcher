<script lang="ts">
  // The Kubiq Client logo. Same drawing as src-tauri/icons/client/kubiq-client.svg (also the in-game mod icon).
  let { size = 24 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
  <rect width="512" height="512" rx="116" fill="#0e0c12" />
  <path d="M256 80 L408 168 L408 344 L256 432 L104 344 L104 168 Z" fill="#9b78f5" />
  <path d="M104 168 L256 256 L408 168 M256 256 L256 432" fill="none" stroke="#0e0c12" stroke-width="24" />
</svg>

<style>
  svg { display: block; flex-shrink: 0; }
</style>
