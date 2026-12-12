<script lang="ts">
  // Front view of a Minecraft skin, drawn from the 64×64 texture on a 16×32 canvas and scaled
  // up without blur: head, body, arms (3 px wide for slim), legs, plus the outer layers
  // (hat, jacket, sleeves, trousers). Old 64×32 skins mirror the right arm/leg.
  let { image, variant = "classic", size = 120 }: { image: string; variant?: "classic" | "slim"; size?: number } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);

  $effect(() => {
    const target = canvas;
    const slim = variant === "slim";
    if (!target) return;
    const img = new Image();
    img.onload = () => {
      const g = target.getContext("2d");
      if (!g) return;
      g.imageSmoothingEnabled = false;
      g.clearRect(0, 0, 16, 32);
      const modern = img.height === 64;
      const aw = slim ? 3 : 4;
      // [sx, sy, w, h, dx, dy]
      const parts: number[][] = [
        [8, 8, 8, 8, 4, 0], // head
        [20, 20, 8, 12, 4, 8], // body
        [44, 20, aw, 12, 4 - aw, 8], // right arm (player's right = left on screen)
        [4, 20, 4, 12, 4, 20], // right leg
      ];
      if (modern) {
        parts.push([36, 52, aw, 12, 12, 8], [20, 52, 4, 12, 8, 20]); // left arm, left leg
        parts.push([40, 8, 8, 8, 4, 0], [20, 36, 8, 12, 4, 8], [44, 36, aw, 12, 4 - aw, 8], [52, 52, aw, 12, 12, 8], [4, 36, 4, 12, 4, 20], [4, 52, 4, 12, 8, 20]);
      } else {
        parts.push([40, 8, 8, 8, 4, 0]); // hat
      }
      for (const [sx, sy, w, h, dx, dy] of parts) g.drawImage(img, sx, sy, w, h, dx, dy, w, h);
      if (!modern) {
        // Old skins: mirror right arm and leg onto the left side.
        g.save();
        g.scale(-1, 1);
        g.drawImage(img, 44, 20, aw, 12, -12 - aw, 8, aw, 12);
        g.drawImage(img, 4, 20, 4, 12, -12, 20, 4, 12);
        g.restore();
      }
    };
    img.src = image;
  });
</script>

<canvas bind:this={canvas} width="16" height="32" style="height:{size}px;width:{size / 2}px"></canvas>

<style>
  canvas { image-rendering: pixelated; display: block; }
</style>
