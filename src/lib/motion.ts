// Helpers for Svelte transitions (in:/out:/animate:). CSS animations follow the motion setting
// through app.css, but Svelte transitions run in JavaScript, so they ask here first.
import { cubicOut } from "svelte/easing";

/** True when animations should play: setting "Ruhig" and Windows animations not switched off. */
export function motionOn(): boolean {
  if (typeof document === "undefined") return false;
  if (document.documentElement.dataset.motion !== "calm") return false;
  return !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Duration in ms, or 0 when animations are off (then the transition simply doesn't show). */
export function dur(ms: number): number {
  return motionOn() ? ms : 0;
}

/** Same feel as --ease-out in app.css (fast start, soft landing). */
export const easeOut = cubicOut;
