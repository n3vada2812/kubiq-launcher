// Writes the block world from src/lib/scene.ts to website/scene.svg (the website is plain HTML).
// Run: node scripts/make-scene.mjs   (Node 22.18+ reads the .ts file directly)
import fs from "node:fs";
import { buildScene, buildSky, VIEW, SKY, MOON } from "../src/lib/scene.ts";

const { stars, clouds, moon } = buildSky();
const rect = ([x, y, w, h]) => `M${x} ${y}h${w}v${h}h-${w}z`;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${VIEW.w} ${VIEW.h}" preserveAspectRatio="xMidYMax slice">` +
  `<rect width="${VIEW.w}" height="${VIEW.h}" fill="${SKY}"/><path fill="#8f7fd0" d="${stars.map(rect).join("")}"/><path fill="${MOON}" d="${rect(moon)}"/>` +
  `<path fill="#2b1f52" d="${clouds.map(rect).join("")}"/>` +
  buildScene().map((p) => `<path fill="${p.fill}" d="${p.d}"/>`).join("") + `</svg>`;
fs.writeFileSync(new URL("../website/scene.svg", import.meta.url), svg);
console.log(`website/scene.svg: ${(svg.length / 1024).toFixed(0)} KB`);
