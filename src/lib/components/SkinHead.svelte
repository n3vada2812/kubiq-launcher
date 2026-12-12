<script lang="ts">
  // The player's head as a small picture, like in the game's player list: the 8×8 face of
  // the skin plus the hat/hair layer on top, scaled up without blurring.
  // Until the skin is there (or for default skins) the first letter of the name is shown.
  import { getSkin } from "$lib/api";

  let { uuid, name, size = 34 }: { uuid: string | null; name: string; size?: number } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let ready = $state(false);

  $effect(() => {
    ready = false;
    if (!uuid || !canvas) return;
    const target = canvas;
    let alive = true;
    getSkin(uuid)
      .then((url) => {
        if (!url || !alive) return;
        const img = new Image();
        img.onload = () => {
          if (!alive) return;
          const ctx = target.getContext("2d");
          if (!ctx) return;
          ctx.imageSmoothingEnabled = false; // crisp pixels, no blur
          ctx.clearRect(0, 0, 8, 8);
          ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8); // face
          ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8); // hat layer (transparent where unused)
          ready = true;
        };
        img.src = url;
      })
      .catch(() => {});
    return () => (alive = false);
  });
</script>

<span class="head" style="width:{size}px;height:{size}px;font-size:{Math.round(size * 0.45)}px">
  <canvas bind:this={canvas} width="8" height="8" class:show={ready}></canvas>
  {#if !ready}{name ? name.charAt(0).toUpperCase() : "?"}{/if}
</span>

<style>
  .head {
    position: relative;
    flex-shrink: 0;
    border-radius: 8px;
    overflow: hidden;
    background: var(--accent);
    color: #fff;
    display: grid;
    place-items: center;
    font-weight: 700;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
    display: none;
  }
  canvas.show { display: block; }
</style>
