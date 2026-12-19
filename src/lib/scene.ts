// Kubiq's block world: one isometric landscape at night, drawn from code (own art, no Minecraft
// textures). Used behind the Kubiq Client page (HeroScene.svelte) and, written to a file by
// scripts/make-scene.mjs, on the website. Flat colors only: depth comes from three shades per
// block and from far rows sitting closer to the sky color (haze), never from a gradient.

export type ScenePath = { d: string; fill: string };

export const VIEW = { w: 1600, h: 900 };
export const SKY = "#1c1338";
export const MOON = "#d9ceff";

const W = 44; // block width on screen
const HW = W / 2; // half width
const HH = W / 4; // half height of a top face
const BH = 24; // height of one block
const ROWS = 62; // diagonal rows, back to front
const HALF = 38; // half the number of columns across
const TOP = 480; // y of the farthest row

/** Small seeded random generator: the landscape looks the same every time. */
function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type RGB = [number, number, number];
const hex = (s: string): RGB => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16)) as RGB;
const mix = (a: RGB, b: RGB, t: number): RGB => a.map((v, i) => v + (b[i] - v) * t) as RGB;
const css = (c: RGB) => "#" + c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");

// top, left, right face per material
const MATERIAL: Record<string, [string, string, string]> = {
  grass: ["#6f4bcf", "#482d96", "#33206f"],
  grass2: ["#6542c2", "#482d96", "#33206f"],
  stone: ["#6a5a9c", "#493c74", "#352a58"],
  snow: ["#e6defc", "#a596dc", "#7a69b8"],
  water: ["#352778", "#2a1e60", "#21174d"],
  leaf: ["#a78bf0", "#7a5ad6", "#5a3db0"],
  trunk: ["#4b3a78", "#3a2c60", "#2a1f49"],
  wall: ["#6a5a9c", "#564684", "#3f3268"],
  roof: ["#e6defc", "#b4a2f0", "#8e78d6"],
  lamp: ["#ffe9c4", "#ffd591", "#f0b763"],
};

/** All blocks as paths in painting order. Same-colored faces of a row share one path, so the
    whole landscape is a few hundred elements instead of thousands. */
export function buildScene(seed = 11): ScenePath[] {
  const r = rng(seed);
  // Cheap value noise on a coarse lattice, smoothed between the points.
  const lattice = new Map<string, number>();
  const at = (x: number, y: number) => {
    const k = x + "," + y;
    if (!lattice.has(k)) lattice.set(k, r());
    return lattice.get(k)!;
  };
  const noise = (x: number, y: number) => {
    const xi = Math.floor(x), yi = Math.floor(y);
    const s = (t: number) => t * t * (3 - 2 * t);
    const fx = s(x - xi), fy = s(y - yi);
    const a = at(xi, yi) + (at(xi + 1, yi) - at(xi, yi)) * fx;
    const b = at(xi, yi + 1) + (at(xi + 1, yi + 1) - at(xi, yi + 1)) * fx;
    return a + (b - a) * fy;
  };
  // A valley: mountains at both sides and at the back, a lake in the middle of the front.
  const height = (u: number, v: number) => {
    const side = Math.min(1, Math.abs(u + 2) / 30);
    const back = Math.max(0, 1 - v / 40);
    const n = noise(u / 5 + 40, v / 5 + 40);
    const fine = noise(u / 2 + 90, v / 2 + 90);
    return Math.max(0, Math.round(side * side * 10 * (0.45 + back * 0.75) + n * 3.4 * (0.5 + side) + fine * 1.1 - 1.5));
  };

  const sky = hex(SKY);
  const shade = (m: string, face: 0 | 1 | 2, v: number) => css(mix(hex(MATERIAL[m][face]), sky, Math.max(0, 0.66 - v / 30)));
  const sx = (u: number) => VIEW.w / 2 + u * HW;
  const sy = (v: number, z: number) => TOP + v * HH - z * BH;

  const out: ScenePath[] = [];
  type Cube = { u: number; z: number; m: string };
  const extra = new Map<number, Cube[]>(); // cubes on top of the terrain, by row
  const put = (u: number, v: number, z: number, m: string) => extra.set(v, [...(extra.get(v) ?? []), { u, z, m }]);

  const hutU = -4, hutV = 22;
  for (let v = 0; v < ROWS; v++) {
    for (let u = -HALF; u <= HALF; u++) {
      if ((u + v) % 2 !== 0) continue;
      const h = height(u, v);
      const steep = Math.abs(u) < HALF - 2 && h >= 1 && h <= 4;
      // Trees: trunk + crown, only where the ground is grass.
      if (steep && v > 5 && v < ROWS - 3 && r() < 0.024 && Math.hypot(u - hutU, v - hutV) > 9) {
        const t = 2 + Math.floor(r() * 2);
        for (let z = 1; z <= t; z++) put(u, v, h + z, "trunk");
        for (const [du, dv] of [[0, -2], [-1, -1], [1, -1], [-2, 0], [0, 0], [2, 0], [-1, 1], [1, 1], [0, 2]]) put(u + du, v + dv, h + t + 1, "leaf");
        for (const [du, dv] of [[0, 0], [-1, -1], [1, -1], [-1, 1], [1, 1]]) if (r() < 0.8) put(u + du, v + dv, h + t + 2, "leaf");
      }
    }
  }
  // A little hut with a lit window at the lake: somebody is home.
  const g = 2; // one block above the water
  for (const [du, dv] of [[0, 0], [-1, 1], [1, 1], [0, 2]]) {
    put(hutU + du, hutV + dv, g, "wall");
    put(hutU + du, hutV + dv, g + 1, du === -1 || (du === 0 && dv === 2) ? "lamp" : "wall");
    put(hutU + du, hutV + dv, g + 2, "roof");
  }
  const flat = (u: number, v: number) => Math.abs(u - hutU) <= 2 && Math.abs(v - 1 - hutV) <= 2;
  const ground = (u: number, v: number) => (flat(u, v) ? g - 1 : height(u, v));

  for (let v = 0; v < ROWS; v++) {
    const row = new Map<string, string>();
    const add = (fill: string, d: string) => row.set(fill, (row.get(fill) ?? "") + d);
    for (let u = -HALF; u <= HALF; u++) {
      if ((u + v) % 2 !== 0) continue;
      const h = ground(u, v);
      const x = sx(u), y = sy(v, h);
      const m = h === 0 ? "water" : h >= 8 ? "snow" : h >= 6 ? "stone" : noise(u / 3, v / 3) > 0.5 ? "grass" : "grass2";
      const body = h >= 6 ? "stone" : m;
      add(shade(m, 0, v), `M${x} ${y - HH}l${HW} ${HH}l${-HW} ${HH}l${-HW} ${-HH}z`);
      // Side faces only down to the neighbor in front: hidden parts are never drawn.
      const dl = h - ground(u - 1, v + 1), dr = h - ground(u + 1, v + 1);
      if (dl > 0) add(shade(body, 1, v), `M${x - HW} ${y}l${HW} ${HH}v${dl * BH}l${-HW} ${-HH}z`);
      if (dr > 0) add(shade(body, 2, v), `M${x + HW} ${y}l${-HW} ${HH}v${dr * BH}l${HW} ${-HH}z`);
    }
    for (const [fill, d] of row) out.push({ fill, d });
    for (const c of (extra.get(v) ?? []).sort((a, b) => a.z - b.z)) {
      const x = sx(c.u), y = sy(v, c.z);
      out.push({ fill: shade(c.m, 1, v), d: `M${x - HW} ${y}l${HW} ${HH}v${BH}l${-HW} ${-HH}z` });
      out.push({ fill: shade(c.m, 2, v), d: `M${x + HW} ${y}l${-HW} ${HH}v${BH}l${HW} ${-HH}z` });
      out.push({ fill: shade(c.m, 0, v), d: `M${x} ${y - HH}l${HW} ${HH}l${-HW} ${HH}l${-HW} ${-HH}z` });
    }
  }
  return out;
}

/** Square stars and flat block clouds, as rectangles [x, y, w, h]. */
export function buildSky(seed = 5) {
  const r = rng(seed);
  const stars = Array.from({ length: 46 }, () => {
    const s = r() < 0.2 ? 5 : 3;
    return [Math.round(r() * VIEW.w), Math.round(r() * 420), s, s] as const;
  });
  const clouds = [
    [150, 250, 220, 22], [205, 228, 110, 22], [1080, 150, 260, 22], [1130, 128, 120, 22], [1200, 172, 190, 22], [640, 70, 150, 18],
  ] as const;
  return { stars, clouds, moon: [262, 118, 138, 138] as const };
}
