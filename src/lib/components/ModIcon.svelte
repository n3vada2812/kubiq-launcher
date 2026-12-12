<script lang="ts">
  // Mod icon from Modrinth, or a colored letter if there is none (or it fails to load).
  let { url, title, size = 48 }: { url: string | null; title: string; size?: number } = $props();
  let failed = $state(false);
  const hue = $derived([...title].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

{#if url && !failed}
  <img class="mod-icon-img" src={url} alt="" width={size} height={size} style="width:{size}px;height:{size}px" onerror={() => (failed = true)} />
{:else}
  <div class="letter" style="width:{size}px;height:{size}px;font-size:{size * 0.45}px;background:hsl({hue} 45% 32%)">
    {title.charAt(0).toUpperCase()}
  </div>
{/if}

<style>
  img, .letter { border-radius: 10px; flex-shrink: 0; object-fit: cover; background: var(--bg-hover); }
  .letter { display: grid; place-items: center; font-weight: 700; color: white; }
</style>
