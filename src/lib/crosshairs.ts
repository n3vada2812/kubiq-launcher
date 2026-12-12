// Ready-made crosshair designs for the Manager. Same fields the Kubiq Client's crosshair
// module uses (style, size, gap, thickness, color "#AARRGGBB", outline).
import type { CrosshairDesign } from "$lib/api";

export const CROSSHAIRS: { id: string; title: string; design: CrosshairDesign }[] = [
  { id: "klassisch", title: "Klassisch", design: { style: "cross", size: 5, gap: 2, thickness: 1, color: "#FFFFFFFF", outline: true } },
  { id: "pvp-punkt", title: "PvP-Punkt", design: { style: "dot", size: 2, gap: 0, thickness: 2, color: "#FFFFFFFF", outline: true } },
  { id: "kubiq", title: "Kubiq", design: { style: "cross_dot", size: 4, gap: 3, thickness: 1, color: "#FFB39DFF", outline: true } },
  { id: "eng", title: "Eng", design: { style: "cross", size: 3, gap: 1, thickness: 1, color: "#FFFFFFFF", outline: false } },
  { id: "weit", title: "Weit", design: { style: "cross", size: 6, gap: 5, thickness: 1, color: "#FFFFFFFF", outline: true } },
  { id: "dick", title: "Kräftig", design: { style: "cross", size: 6, gap: 2, thickness: 2, color: "#FFFFFFFF", outline: true } },
  { id: "neon", title: "Neon", design: { style: "cross", size: 5, gap: 2, thickness: 1, color: "#FF5CE1FF", outline: true } },
  { id: "ring", title: "Ring", design: { style: "circle", size: 6, gap: 2, thickness: 1, color: "#FFFFFFFF", outline: true } },
  { id: "ring-punkt", title: "Ring mit Punkt", design: { style: "circle_dot", size: 6, gap: 2, thickness: 1, color: "#FFFFFFFF", outline: true } },
  { id: "t", title: "T-Form", design: { style: "t", size: 5, gap: 2, thickness: 1, color: "#FFFFFFFF", outline: true } },
  { id: "rot", title: "Rot", design: { style: "cross_dot", size: 4, gap: 2, thickness: 1, color: "#FFFF4D4D", outline: true } },
  { id: "gelb", title: "Gelb", design: { style: "cross", size: 5, gap: 2, thickness: 1, color: "#FFFFE14D", outline: true } },
];

/** "#AARRGGBB" → CSS rgba() */
export function cssColor(argb: string) {
  const n = parseInt(argb.slice(1), 16);
  const a = ((n >>> 24) & 255) / 255;
  return `rgba(${(n >>> 16) & 255}, ${(n >>> 8) & 255}, ${n & 255}, ${a.toFixed(2)})`;
}
