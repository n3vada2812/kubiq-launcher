<script lang="ts" module>
  // Each instance gets a stable color from its name, so covers are easy to tell apart
  // and stay the same after a restart. Same name = same color.
  // Only hues that sit well next to the brand purple: no mustard, olive or green (those
  // looked muddy on dark glass, and green is kept for nothing but the mod check).
  const HUES = [250, 262, 274, 286, 298, 310, 322, 334, 346, 358, 200, 214, 228];
  export function instanceHue(name: string): number {
    const seed = [...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 9973, 7);
    return HUES[seed % HUES.length];
  }

  // Small seeded random generator (mulberry32): the same name always gives the same
  // "random" numbers, so an instance's island never changes between starts.
  function rng(seedText: string) {
    let a = [...seedText].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 2654435761), 1779033703) >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  type Cube = { x: number; y: number; z: number; kind: "top" | "soil" | "crystal" | "trunk" };
  type Prop = "tree" | "crystal" | "pillar" | "none";

  /** A little floating island made of cubes: a height map on a 5×5 grid, round-ish shape. */
  function island(name: string, prop: Prop = "crystal"): Cube[] {
    const rand = rng(name);
    const N = 5;
    const cubes: Cube[] = [];
    for (let x = 0; x < N; x++) {
      for (let y = 0; y < N; y++) {
        // Distance from the middle: corners are left out or kept low, so it looks like an island.
        const d = Math.hypot(x - 2, y - 2);
        if (d > 2.6 || (d > 2.1 && rand() < 0.6)) continue;
        const h = Math.max(1, Math.round(3.2 - d + rand() * 1.4));
        for (let z = 0; z < h; z++) cubes.push({ x, y, z, kind: z === h - 1 ? "top" : "soil" });
      }
    }
    const tops = cubes.filter((c) => c.kind === "top");
    const free = (x: number, y: number, z: number) => !cubes.some((c) => c.x === x && c.y === y && c.z === z);
    if (prop === "tree") {
      // A small tree on the highest middle block: trunk of 2, then a leaf crown in the accent color.
      const t = tops.filter((c) => Math.hypot(c.x - 2, c.y - 2) < 1.5).sort((a, b) => b.z - a.z)[0] ?? tops[0];
      if (t) {
        cubes.push({ x: t.x, y: t.y, z: t.z + 1, kind: "trunk" }, { x: t.x, y: t.y, z: t.z + 2, kind: "trunk" });
        for (const [dx, dy] of [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]]) {
          if (free(t.x + dx, t.y + dy, t.z + 3)) cubes.push({ x: t.x + dx, y: t.y + dy, z: t.z + 3, kind: "crystal" });
        }
        if (free(t.x, t.y, t.z + 4)) cubes.push({ x: t.x, y: t.y, z: t.z + 4, kind: "crystal" });
      }
    } else if (prop === "pillar") {
      // A short column of the accent block (copper, nether brick …) plus one loose block.
      const t = tops[Math.floor(rand() * tops.length)];
      if (t) for (let z = 1; z <= 2 + Math.floor(rand() * 2); z++) cubes.push({ x: t.x, y: t.y, z: t.z + z, kind: "crystal" });
      const u = tops[Math.floor(rand() * tops.length)];
      if (u && free(u.x, u.y, u.z + 1)) cubes.push({ x: u.x, y: u.y, z: u.z + 1, kind: "crystal" });
    } else if (prop === "crystal") {
      // One or two "crystals" on top: the purple accent, Kubiq's signature.
      for (let i = 0; i < 1 + Math.floor(rand() * 2); i++) {
        const t = tops[Math.floor(rand() * tops.length)];
        if (t && free(t.x, t.y, t.z + 1)) cubes.push({ x: t.x, y: t.y, z: t.z + 1, kind: "crystal" });
      }
    }
    // Painter's order: back to front, bottom to top, so nearer cubes cover farther ones.
    return cubes.sort((a, b) => a.x + a.y - (b.x + b.y) || a.z - b.z);
  }

  // Isometric projection of a unit cube at (x, y, z). Returns the 3 visible faces as SVG paths.
  const S = 10; // cube edge in SVG units
  const W = S * 0.866; // half-width of a cube in iso view (cos 30°)
  function faces(c: Cube) {
    const cx = (c.x - c.y) * W;
    const cy = (c.x + c.y) * S * 0.5 - c.z * S;
    const top = `M${cx} ${cy - S}l${W} ${S / 2}l${-W} ${S / 2}l${-W} ${-S / 2}z`;
    const left = `M${cx - W} ${cy - S / 2}l${W} ${S / 2}v${S}l${-W} ${-S / 2}z`;
    const right = `M${cx + W} ${cy - S / 2}l${-W} ${S / 2}v${S}l${W} ${-S / 2}z`;
    return { top, left, right };
  }
</script>

<script lang="ts">
  // The "title image" of an instance: a flat color with its own little block island.
  // No gradients: every cube face is one flat color, three shades per cube give the depth.
  import type { Snippet } from "svelte";
  import { dropFor } from "$lib/drops";

  let {
    name,
    height = 110,
    /** "card" = island in the middle-right; "banner" = bigger island at the far right;
        "panel" = wide picture, island in the middle (library side panel);
        "tile" = fills its parent (square library tile), island centered in the upper part;
        "icon" = square library icon, only the island, centered and filling it. */
    variant = "card",
    /** 0..1: how much of the island is built (launch screen). 1 = complete (default). */
    built = 1,
    /** Minecraft version: the island takes that update's colors and prop (drops.ts). */
    gameVersion = null,
    children,
  }: { name: string; height?: number | string; variant?: "card" | "banner" | "panel" | "tile" | "icon"; built?: number; gameVersion?: string | null; children?: Snippet } = $props();

  const drop = $derived(dropFor(gameVersion));
  // Square icon: crop the drawing to the island itself (the floaters sit further left and stay out).
  const viewBox = $derived(
    variant === "icon"
      ? drop?.prop === "tree" ? "-52 -66 104 104" : drop?.prop === "pillar" ? "-50 -56 100 100" : "-48 -48 96 96"
      : drop?.prop === "tree" ? "-92 -62 140 98" : drop?.prop === "pillar" ? "-92 -50 140 86" : "-92 -42 140 78",
  );
  const hue = $derived(drop?.hue ?? instanceHue(name));
  const allCubes = $derived(island(name, drop?.prop ?? "crystal"));
  // Painter's order already goes bottom/back first, so taking the first N cubes "builds" the island.
  const cubes = $derived(built >= 1 ? allCubes : allCubes.slice(0, Math.max(1, Math.round(built * allCubes.length))));

  // Colors per cube kind: [top, left, right] face.
  const shades = $derived({
    top: [`hsl(${hue} 62% 70%)`, `hsl(${hue} 46% 50%)`, `hsl(${hue} 44% 39%)`],
    soil: [`hsl(${hue} 30% 36%)`, `hsl(${hue} 30% 29%)`, `hsl(${hue} 32% 22%)`],
    crystal: drop?.accent ?? ["#c9b6ff", "#9a76ff", "#7a4cf0"],
    trunk: [`hsl(${hue} 20% 30%)`, `hsl(${hue} 22% 22%)`, `hsl(${hue} 22% 17%)`],
  });

  // A few lonely cubes floating around the island, also seeded from the name.
  const floaters = $derived.by(() => {
    const r = rng(name + "#");
    // x/y in the island's drawing units, left of the island; s = scale of the mini cube.
    return Array.from({ length: 3 }, (_, i) => ({ x: -78 + i * 17 + r() * 8, y: -22 + r() * 40, s: 0.35 + r() * 0.3, d: r() * 3 }));
  });
</script>

<div class="cover {variant}" style="height: {typeof height === 'number' ? height + 'px' : height}; background: hsl({hue} 38% 27%)">
  <!-- One drawing: island on the right, mini cubes floating to its left. -->
  <svg class="island" {viewBox} aria-hidden="true">
    <!-- Square moon behind the island, one step lighter than the sky. -->
    {#if variant !== "icon"}<rect x="-64" y={drop?.prop === "tree" ? -50 : -38} width="30" height="30" fill="hsl({hue} 42% 38%)" />{/if}
    {#each variant === "banner" ? [] : floaters as fl, i (i)}
      {@const f = faces({ x: 0, y: 0, z: 0, kind: "soil" })}
      <g class="floater" transform="translate({fl.x} {fl.y}) scale({fl.s})">
        <path d={f.left} fill={shades.soil[1]} />
        <path d={f.right} fill={shades.soil[2]} />
        <path d={f.top} fill={shades.top[1]} />
      </g>
    {/each}
    {#each cubes as c, i (i)}
      {@const f = faces(c)}
      {@const col = shades[c.kind]}
      <g class:crystal={c.kind === "crystal"} class:fresh={built < 1 && i === cubes.length - 1}>
        <path d={f.left} fill={col[1]} />
        <path d={f.right} fill={col[2]} />
        <path d={f.top} fill={col[0]} />
      </g>
    {/each}
  </svg>
  {@render children?.()}
</div>

<style>
  .cover { position: relative; overflow: hidden; }
  .island {
    position: absolute;
    height: 92%;
    right: 18%;
    top: 2%;
  }
  /* "Ruhig": the newest cube drops in from a little above while the island is being built. */
  :global(html[data-motion="calm"]) .fresh { animation: drop 0.2s ease-out; }
  @keyframes drop { from { transform: translateY(-6px); opacity: 0; } to { transform: none; opacity: 1; } }
  /* Wide and low (library side panel): island in the middle, cropped a little at the bottom. */
  .panel .island { height: 118%; left: 50%; right: auto; top: -2%; transform: translateX(-62%); }
  .banner .island { height: 125%; right: 31%; top: -8%; } /* left of the buttons, so they never sit on the island */
  /* Square tile: size by width (the drawing is wider than tall), leave room for the caption below. */
  .icon .island { inset: 8%; width: 84%; height: 84%; }
  .tile .island { height: auto; width: 96%; right: 2%; top: 1%; }
</style>
