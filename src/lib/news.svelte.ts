// News from the Kubiq team (phase 4), shown on the News page with a "new" count in the sidebar.
// Posts come from our social server: reading needs no account, commenting goes through the
// friends sign-in (social.svelte.ts `api`). Post text is plain text with a few simple rules
// (parseBody below); it is never rendered as HTML.

import { socialApi } from "./api";
import { api } from "./social.svelte";

export interface Post {
  id: number;
  title: string;
  body: string;
  tag: "news" | "update" | "event";
  pinned: boolean;
  created: number;
  edited: number | null;
  author: { uuid: string; name: string };
  comments: number;
}

export interface Comment {
  id: number;
  author: { uuid: string; name: string; admin: boolean };
  text: string;
  created: number;
}

const SEEN_KEY = "kubiq.newsSeen";

export const news = $state({
  posts: [] as Post[],
  loaded: false,
  error: "",
  /** highest post id the player has seen on the News page */
  seen: Number(localStorage.getItem(SEEN_KEY) ?? 0),
});

/** Posts newer than the last visit of the News page (for the sidebar count). */
export const newsUnread = () => news.posts.filter((p) => p.id > news.seen).length;

async function get<T>(path: string): Promise<T> {
  const r = await fetch((await socialApi()) + path);
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data.message ?? `HTTP ${r.status}`);
  return data as T;
}

export async function loadNews() {
  try {
    news.posts = (await get<{ posts: Post[] }>("/news")).posts;
    news.error = "";
    // First start ever: count nothing as new (old posts aren't news to a new player).
    if (localStorage.getItem(SEEN_KEY) === null) markNewsSeen();
  } catch (e) {
    news.error = String(e instanceof Error ? e.message : e);
  }
  news.loaded = true;
}

export function markNewsSeen() {
  news.seen = Math.max(0, ...news.posts.map((p) => p.id));
  localStorage.setItem(SEEN_KEY, String(news.seen));
}

let timer: ReturnType<typeof setInterval> | null = null;
/** Loads now and then every 30 minutes. */
export function startNews() {
  if (timer) return;
  loadNews();
  timer = setInterval(loadNews, 30 * 60_000);
}

export const loadPost = (id: number) => get<{ post: Post; comments: Comment[] }>(`/news/${id}`);
export const addComment = (id: number, text: string) => api<{ comment: Comment }>(`/news/${id}/comments`, { body: { text } });
export const deleteComment = (id: number) => api(`/comments/${id}`, { method: "DELETE" });
export const reportComment = (c: Comment, reason: string) => api("/report", { body: { uuid: c.author.uuid, commentId: c.id, reason } });

// ---- post text → blocks (paragraphs, "- " lists, "## " headings, **bold**, https links) ----

export type Part = { text: string; bold?: boolean; href?: string };
export type Block = { kind: "p" | "h" | "ul"; lines: Part[][] };

function inline(text: string): Part[] {
  const out: Part[] = [];
  const re = /\*\*(.+?)\*\*|(https:\/\/[^\s<>()]+[^\s<>().,!?:;])/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push({ text: text.slice(last, m.index) });
    out.push(m[1] ? { text: m[1], bold: true } : { text: m[2], href: m[2] });
    last = re.lastIndex;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out;
}

export function parseBody(text: string): Block[] {
  return text
    .replace(/\r/g, "")
    .split(/\n{2,}/)
    .filter((b) => b.trim())
    .map((block) => {
      const lines = block.split("\n");
      if (lines.every((l) => /^\s*[-*] /.test(l))) return { kind: "ul", lines: lines.map((l) => inline(l.replace(/^\s*[-*] /, ""))) };
      if (lines.length === 1 && lines[0].startsWith("## ")) return { kind: "h", lines: [inline(lines[0].slice(3))] };
      return { kind: "p", lines: lines.map(inline) };
    });
}

/** First paragraph as plain text, for the cards. */
export const excerpt = (p: Post) => p.body.split(/\n{2,}/)[0].replace(/\*\*/g, "").replace(/^## /, "");
