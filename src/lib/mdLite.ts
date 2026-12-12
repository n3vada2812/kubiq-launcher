// Turns a mod author's Markdown release notes into plain lines for display. No HTML is ever
// rendered (the text comes from strangers on Modrinth), so it is shown with normal text nodes:
// headings become bold lines, list items become bullets, links keep only their text.

export type MdLine = { kind: "head" | "item" | "text"; text: string };

function inline(s: string): string {
  return s
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "") // images
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1") // links → their text
    .replace(/<[^>]+>/g, "") // stray HTML tags
    .replace(/(\*\*|__|`)/g, "")
    .replace(/(^|\s)[*_]([^*_]+)[*_](?=\s|$)/g, "$1$2")
    .trim();
}

export function mdLines(md: string, max = 40): MdLine[] {
  const out: MdLine[] = [];
  for (const raw of md.replace(/\r/g, "").split("\n")) {
    const line = raw.trim();
    if (!line || /^(-{3,}|\*{3,}|_{3,})$/.test(line)) continue;
    const head = line.match(/^#{1,6}\s+(.*)$/);
    const item = line.match(/^(?:[-*+]|\d+[.)])\s+(.*)$/);
    const text = inline(head?.[1] ?? item?.[1] ?? line);
    if (!text) continue;
    out.push({ kind: head ? "head" : item ? "item" : "text", text });
    if (out.length >= max) break;
  }
  return out;
}
