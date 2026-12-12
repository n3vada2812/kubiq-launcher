// Generates the smooth UI shapes of the Kubiq Client (white, tinted at draw time) as 4x
// resolution PNGs with anti-aliased edges, plus their nine-slice .mcmeta. Minecraft draws GUI
// sprites in "GUI pixels" (2-4 real pixels each); a 4x texture keeps corners smooth.
// Run: node tools/make-sprites.cjs   (output: src/main/resources/assets/kubiqclient/textures/gui/sprites)
const fs = require("fs"), zlib = require("zlib"), path = require("path");
const out = path.join(__dirname, "../src/main/resources/assets/kubiqclient/textures/gui/sprites");
fs.mkdirSync(out, { recursive: true });
const D = 4; // texture pixels per GUI pixel

function crc32(buf) {
  let c, crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = (crc >>> 8) ^ c;
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
function png(w, h, alphaAt) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    for (let x = 0; x < w; x++) {
      const i = y * (w * 4 + 1) + 1 + x * 4;
      raw[i] = raw[i + 1] = raw[i + 2] = 255;
      raw[i + 3] = Math.round(255 * alphaAt(x, y));
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
// Coverage of a rounded rect (size s x s texture px, radius r px), 4x4 supersampled.
function rounded(s, r, ring) {
  return (x, y) => {
    let hit = 0;
    for (let sy = 0; sy < 4; sy++) for (let sx = 0; sx < 4; sx++) {
      const px = x + (sx + 0.5) / 4, py = y + (sy + 0.5) / 4;
      const inside = (rr, inset) => {
        const cx = Math.min(Math.max(px, inset + rr), s - inset - rr), cy = Math.min(Math.max(py, inset + rr), s - inset - rr);
        return (px - cx) ** 2 + (py - cy) ** 2 <= rr * rr && px >= inset && py >= inset && px <= s - inset && py <= s - inset;
      };
      if (inside(r, 0) && !(ring && inside(Math.max(r - ring, 0.01), ring))) hit++;
    }
    return hit / 16;
  };
}
function sprite(name, logical, radius, ring, scaling) {
  const s = logical * D;
  fs.writeFileSync(path.join(out, name + ".png"), png(s, s, rounded(s, radius * D, ring ? ring * D : 0)));
  fs.writeFileSync(path.join(out, name + ".png.mcmeta"), JSON.stringify({ gui: { scaling: scaling } }, null, 2) + "\n");
}
const nine = (size, border) => ({ type: "nine_slice", width: size, height: size, border });
sprite("round_sm", 8, 2, 0, nine(8, 3));        // buttons, inputs
sprite("round", 16, 5, 0, nine(16, 6));          // cards
sprite("round_lg", 24, 9, 0, nine(24, 10));      // panels, main menu buttons
sprite("round_outline", 16, 5, 0.5, nine(16, 6)); // 0.5 px border (hover / focus ring)
sprite("circle", 8, 4, 0, { type: "stretch" });   // switch knob, dots
console.log("ok");
