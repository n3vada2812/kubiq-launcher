// Short confetti burst for big "done!" moments (a modpack is installed, a pack is in an
// instance). Only for those: if it came after every little action it would get annoying fast.
//
// Little square "blocks" in Kubiq purple shades + white (no green/orange/red: those colors
// belong to the mod check). They shoot out of the corner where the success notice appears,
// fall with gravity, spin and fade out within ~1.4 s. One temporary <canvas> on top of the app,
// removed afterwards. Does nothing when animations are off.
import { motionOn } from "./motion";

const COLORS = ["#7a4cf0", "#9a78f5", "#c3adfa", "#5b2fd6", "#ffffff"];

interface Bit { x: number; y: number; vx: number; vy: number; size: number; rot: number; spin: number; color: string }

export function confetti(count = 48) {
  if (!motionOn()) return;

  const canvas = document.createElement("canvas");
  const dpr = window.devicePixelRatio || 1;
  const w = window.innerWidth;
  const h = window.innerHeight;
  canvas.width = w * dpr;
  canvas.height = h * dpr;
  // pointer-events none: you can keep clicking while it falls.
  canvas.style.cssText = "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:200";
  document.body.appendChild(canvas);
  const ctx = canvas.getContext("2d")!;
  ctx.scale(dpr, dpr);

  // Start point: bottom right, where the toast is. Shoot up and to the left in a fan.
  const ox = w - 120;
  const oy = h - 60;
  const bits: Bit[] = Array.from({ length: count }, () => {
    const angle = (-90 - 10 - Math.random() * 60) * (Math.PI / 180); // −100° … −160°
    const speed = 7 + Math.random() * 7;
    return {
      x: ox, y: oy,
      vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed,
      size: 5 + Math.random() * 5,
      rot: Math.random() * Math.PI, spin: (Math.random() - 0.5) * 0.3,
      color: COLORS[Math.floor(Math.random() * COLORS.length)],
    };
  });

  const life = 1400;
  const start = performance.now();
  let last = start;
  function frame(now: number) {
    // Step size from real time, so it looks the same on 60 Hz and 144 Hz screens.
    const k = Math.min((now - last) / 16.7, 3);
    last = now;
    const t = (now - start) / life;
    ctx.clearRect(0, 0, w, h);
    ctx.globalAlpha = t < 0.6 ? 1 : Math.max(0, 1 - (t - 0.6) / 0.4); // fade out in the last 40 %
    for (const b of bits) {
      b.vy += 0.32 * k;            // gravity
      b.vx *= Math.pow(0.985, k);  // a little air drag
      b.x += b.vx * k;
      b.y += b.vy * k;
      b.rot += b.spin * k;
      ctx.save();
      ctx.translate(b.x, b.y);
      ctx.rotate(b.rot);
      ctx.fillStyle = b.color;
      ctx.fillRect(-b.size / 2, -b.size / 2, b.size, b.size);
      ctx.restore();
    }
    if (t < 1) requestAnimationFrame(frame);
    else canvas.remove();
  }
  requestAnimationFrame(frame);
}
