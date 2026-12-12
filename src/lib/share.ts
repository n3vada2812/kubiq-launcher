import { t } from "$lib/i18n.svelte";
// Share codes: a crosshair, an own pack or a skin as one line of text, to paste into Discord or
// a chat. Format: "KUBIQ:" + base64url(deflate(JSON)). Packs only carry Modrinth ids (names and
// icons are looked up again when the code is read), so even a 50-mod pack stays short.
// Skins carry the PNG itself (a few KB), so they also have "save as file".
import type { ContentKind, CrosshairDesign } from "$lib/api";

export type Shared =
  | { t: "x"; n: string; d: CrosshairDesign }
  // "m:<id>" mod, "r:<id>" resource pack, "s:<id>" shader. g/l: Minecraft version and loader
  // when the list comes from an instance (so the receiver knows what it is made for).
  | { t: "p"; n: string; i: string[]; g?: string; l?: string }
  | { t: "s"; n: string; v: "classic" | "slim"; d: string }; // d = PNG as base64

const PREFIX = "KUBIQ:";
export const KIND_LETTER: Record<ContentKind, string> = { mod: "m", resourcepack: "r", shader: "s" };
export const LETTER_KIND: Record<string, ContentKind> = { m: "mod", r: "resourcepack", s: "shader" };

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream) {
  const out = new Blob([bytes as BlobPart]).stream().pipeThrough(stream);
  return new Uint8Array(await new Response(out).arrayBuffer());
}

function toB64Url(bytes: Uint8Array) {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromB64Url(text: string) {
  const s = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

export async function encode(item: Shared): Promise<string> {
  const json = new TextEncoder().encode(JSON.stringify(item));
  return PREFIX + toB64Url(await pipe(json, new CompressionStream("deflate-raw")));
}

/** Reads a code (also when it's somewhere inside pasted text). Throws a readable German error. */
export async function decode(text: string): Promise<Shared> {
  const m = text.match(/KUBIQ:([A-Za-z0-9_-]+)/);
  if (!m) throw new Error(t("Kein Kubiq-Code gefunden. Er fängt mit „KUBIQ:“ an."));
  if (m[1].length > 200_000) throw new Error(t("Code ist zu lang."));
  let v: unknown;
  try {
    v = JSON.parse(new TextDecoder().decode(await pipe(fromB64Url(m[1]), new DecompressionStream("deflate-raw"))));
  } catch {
    throw new Error(t("Code ist beschädigt oder unvollständig kopiert."));
  }
  const o = v as Record<string, unknown>;
  const name = typeof o?.n === "string" ? o.n.slice(0, 60) : "";
  if (o?.t === "x" && o.d && typeof o.d === "object") return { t: "x", n: name || t("Geteiltes Fadenkreuz"), d: o.d as CrosshairDesign };
  if (o?.t === "p" && Array.isArray(o.i)) {
    const items = o.i.filter((x): x is string => typeof x === "string" && /^[mrs]:[A-Za-z0-9_-]{1,64}$/.test(x)).slice(0, 300);
    const g = typeof o.g === "string" && /^[\w.\- ]{1,32}$/.test(o.g) ? o.g : undefined;
    const l = typeof o.l === "string" && ["fabric", "forge", "neoforge", "quilt"].includes(o.l) ? o.l : undefined;
    return { t: "p", n: name || t("Geteiltes Pack"), i: items, g, l };
  }
  if (o?.t === "s" && typeof o.d === "string") return { t: "s", n: name || t("Geteilter Skin"), v: o.v === "slim" ? "slim" : "classic", d: o.d };
  throw new Error(t("Unbekannte Art von Code."));
}

/** Web page that shows a shared list to people without Kubiq (website/share.html). The code
 *  sits after "#", which the browser never sends to the server; Kubiq reads the link too. */
export const SHARE_PAGE = "https://kubiq-launcher.pages.dev/share#";

/** Copies the code and returns it (for a toast). Packs are copied as a link to the share page. */
export async function copyCode(item: Shared) {
  const code = await encode(item);
  await navigator.clipboard.writeText(item.t === "p" ? SHARE_PAGE + code : code);
  return code;
}
