<script lang="ts" module>
  // Result per picture, so a list of 100 mods doesn't count colors again on every re-render.
  const PIXEL = new Map<string, boolean>();
  // Sharp copies of pixel-art icons, per picture and size (data URLs).
  const SHARP = new Map<string, string>();
</script>

<script lang="ts">
  // Mod icon from Modrinth, or a colored letter if there is none (or it fails to load).
  let { url, title, size = 48 }: { url: string | null; title: string; size?: number } = $props();
  let failed = $state(false);
  // Pixel-art icons (Fabric API: 16x16 art stored as 500x500) turn into a blurry blob when the
  // browser smooths them down to 48 px. Pixel art has very few colors, photos and drawn logos
  // have hundreds (soft edges): count them once and draw pixel art with hard pixels instead.
  // Only for Modrinth's CDN, which allows reading the pixels (CORS); others keep smoothing.
  let pixel = $state(false);
  let sharp = $state<string | null>(null);
  let img = $state<HTMLImageElement>();
  const readable = $derived(!!url && url.startsWith("https://cdn.modrinth.com/"));
  // A picture from the cache can be finished before the load handler is attached, so the
  // check also runs when the element already says "complete".
  $effect(() => {
    void url;
    pixel = !!url && PIXEL.get(url) === true;
    sharp = url ? SHARP.get(url + "@" + size) ?? null : null;
    if (img?.complete && img.naturalWidth) detect(img);
  });
  function loaded(e: Event) {
    detect(e.currentTarget as HTMLImageElement);
  }
  function detect(img: HTMLImageElement) {
    if (!readable || !url || !img.naturalWidth) return;
    const known = PIXEL.get(url);
    if (known !== undefined) {
      pixel = known;
      if (known && !SHARP.has(url + "@" + size)) makeSharp(img);
      return;
    }
    pixel = isPixelArt(img);
    PIXEL.set(url, pixel);
    if (pixel) makeSharp(img);
  }
  // The browser smooths pictures when it shrinks them (image-rendering only reliably helps
  // when enlarging), so pixel art is redrawn here at the exact size with hard pixels.
  function makeSharp(img: HTMLImageElement) {
    if (!url) return;
    const key = url + "@" + size;
    try {
      const px = Math.round(size * (window.devicePixelRatio || 1));
      const c = document.createElement("canvas");
      c.width = c.height = px;
      const g = c.getContext("2d");
      if (!g) return;
      g.imageSmoothingEnabled = false;
      g.drawImage(img, 0, 0, px, px);
      sharp = c.toDataURL();
      SHARP.set(key, sharp);
    } catch {
      // can't be read: the normal picture stays
    }
  }
  function isPixelArt(img: HTMLImageElement): boolean {
    if (img.naturalWidth <= 64) return true;
    try {
      const n = 96;
      const c = document.createElement("canvas");
      c.width = c.height = n;
      const g = c.getContext("2d", { willReadFrequently: true });
      if (!g) return false;
      g.imageSmoothingEnabled = false;
      g.drawImage(img, 0, 0, n, n);
      const data = g.getImageData(0, 0, n, n).data;
      const colors = new Set<number>();
      for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] < 128) continue; // see-through background
        colors.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
        if (colors.size > 64) return false;
      }
      return colors.size > 0;
    } catch {
      return false; // picture can't be read: keep the normal look
    }
  }
  const hue = $derived([...title].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

{#if url && !failed}
  <img bind:this={img} class="mod-icon-img" src={sharp ?? url} crossorigin={readable ? "anonymous" : undefined} alt="" width={size} height={size} class:pixel style="width:{size}px;height:{size}px" onload={loaded} onerror={() => (failed = true)} />
{:else}
  <div class="letter" style="width:{size}px;height:{size}px;font-size:{size * 0.45}px;background:hsl({hue} 45% 32%)">
    {title.charAt(0).toUpperCase()}
  </div>
{/if}

<style>
  img, .letter { border-radius: 10px; flex-shrink: 0; object-fit: cover; background: var(--bg-hover); }
  img.pixel { image-rendering: pixelated; }
  .letter { display: grid; place-items: center; font-weight: 700; color: white; }
</style>
