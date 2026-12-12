// Draws the two pictures of the Windows installer (NSIS) as BMP files:
//   src-tauri/installer/sidebar.bmp  164 x 314  welcome + finish page (left strip)
//   src-tauri/installer/header.bmp   150 x 57   top of the other pages
// NSIS only takes BMP, and we have no image tool installed, so this is a tiny rasterizer:
// the "Monolith" logo (same shapes as src-tauri/icons/kubiq.svg) is filled as polygons with
// 4x4 supersampling for smooth edges. Flat colors only (brand rule).
//
//   node scripts/make-installer-images.mjs
import { mkdirSync, writeFileSync } from "node:fs";

const PURPLE = [0x7a, 0x4c, 0xf0];
const WHITE = [255, 255, 255];
const NEAR_BLACK = [0x13, 0x10, 0x1b]; // Kubiq's dark sidebar color
const SS = 4; // samples per pixel per axis

/** Image as RGB float buffer. */
function image(w, h, bg) {
  const px = new Float32Array(w * h * 3);
  for (let i = 0; i < w * h; i++) px.set(bg, i * 3);
  return { w, h, px };
}

/** Point inside polygon (even-odd rule). */
function inside(poly, x, y) {
  let c = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) c = !c;
  }
  return c;
}

/** Fills a shape given as test function (x, y) → bool, with antialiasing. */
function fill(img, test, color, box) {
  const [x0, y0, x1, y1] = box.map((v, i) => (i < 2 ? Math.max(0, Math.floor(v)) : Math.min(i === 2 ? img.w : img.h, Math.ceil(v))));
  for (let y = y0; y < y1; y++)
    for (let x = x0; x < x1; x++) {
      let hit = 0;
      for (let sy = 0; sy < SS; sy++)
        for (let sx = 0; sx < SS; sx++) if (test(x + (sx + 0.5) / SS, y + (sy + 0.5) / SS)) hit++;
      if (!hit) continue;
      const a = hit / (SS * SS);
      const i = (y * img.w + x) * 3;
      for (let k = 0; k < 3; k++) img.px[i + k] = img.px[i + k] * (1 - a) + color[k] * a;
    }
}

/** Thick straight line as a polygon (for the three "cuts"). */
function lineQuad([ax, ay], [bx, by], width) {
  const len = Math.hypot(bx - ax, by - ay);
  const nx = (-(by - ay) / len) * (width / 2);
  const ny = ((bx - ax) / len) * (width / 2);
  return [[ax + nx, ay + ny], [bx + nx, by + ny], [bx - nx, by - ny], [ax - nx, ay - ny]];
}

/** The logo (512-unit design) at position (ox, oy) with edge length `size`. */
function logo(img, ox, oy, size) {
  const s = size / 512;
  const P = (x, y) => [ox + x * s, oy + y * s];
  const r = 116 * s;
  // Rounded purple tile.
  fill(img, (x, y) => {
    const lx = Math.min(Math.max(x, ox + r), ox + size - r);
    const ly = Math.min(Math.max(y, oy + r), oy + size - r);
    return x >= ox && x <= ox + size && y >= oy && y <= oy + size && Math.hypot(x - lx, y - ly) <= r;
  }, PURPLE, [ox, oy, ox + size, oy + size]);
  // White block silhouette.
  const hex = [P(256, 80), P(408, 168), P(408, 344), P(256, 432), P(104, 344), P(104, 168)];
  fill(img, (x, y) => inside(hex, x, y), WHITE, [ox, oy, ox + size, oy + size]);
  // Three thin cuts in purple.
  const w = 24 * s;
  for (const [a, b] of [[P(104, 168), P(256, 256)], [P(256, 256), P(408, 168)], [P(256, 256), P(256, 432)]]) {
    const q = lineQuad(a, b, w);
    fill(img, (x, y) => inside(q, x, y), PURPLE, [ox, oy, ox + size, oy + size]);
  }
}

/** 24-bit BMP (rows bottom-up, padded to 4 bytes). */
function bmp(img) {
  const row = Math.ceil((img.w * 3) / 4) * 4;
  const size = 54 + row * img.h;
  const b = Buffer.alloc(size);
  b.write("BM", 0);
  b.writeUInt32LE(size, 2);
  b.writeUInt32LE(54, 10);
  b.writeUInt32LE(40, 14);
  b.writeInt32LE(img.w, 18);
  b.writeInt32LE(img.h, 22);
  b.writeUInt16LE(1, 26);
  b.writeUInt16LE(24, 28);
  b.writeUInt32LE(row * img.h, 34);
  for (let y = 0; y < img.h; y++)
    for (let x = 0; x < img.w; x++) {
      const i = (y * img.w + x) * 3;
      const o = 54 + (img.h - 1 - y) * row + x * 3;
      b[o] = Math.round(img.px[i + 2]);
      b[o + 1] = Math.round(img.px[i + 1]);
      b[o + 2] = Math.round(img.px[i]);
    }
  return b;
}

const out = new URL("../src-tauri/installer/", import.meta.url);
mkdirSync(out, { recursive: true });

// Sidebar: calm dark strip, logo in the upper third. No text: NSIS writes the welcome text
// next to it, in the user's language.
const side = image(164, 314, NEAR_BLACK);
logo(side, (164 - 76) / 2, 64, 76);
writeFileSync(new URL("sidebar.bmp", out), bmp(side));

// Header: NSIS draws it on white, left of the page title. Small logo, lots of air.
const head = image(150, 57, WHITE);
logo(head, 14, (57 - 36) / 2, 36);
writeFileSync(new URL("header.bmp", out), bmp(head));

console.log("installer images written to src-tauri/installer/");
