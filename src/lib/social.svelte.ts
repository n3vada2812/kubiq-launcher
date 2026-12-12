// Friends + chat, shared by the whole launcher (sidebar badge, Friends page, toasts).
// Talks to our social server (social/ folder) with the session from social.rs:
//   - REST (fetch) for lists, history, sending
//   - one WebSocket for live events (new message, friend request, presence)
// The server is the source of truth; this file only keeps what the UI shows right now.

import { socialCertificate, socialToken, socialStore, socialApi } from "./api";
import { toast } from "./toast.svelte";
import { t } from "./i18n.svelte";

export interface Friend {
  uuid: string;
  name: string;
  status: "offline" | "launcher" | "playing" | "web";
  detail: string;
  lastSeen: number;
  /** friend = accepted, incoming/outgoing = open request */
  state: "friend" | "incoming" | "outgoing";
}

export interface Message {
  id: number;
  from: string;
  to: string;
  kind: "text" | "invite";
  text: string;
  data: { address?: string } | null;
  created: number;
}

export const social = $state({
  /** idle = not started, connecting, ready, error (message in `error`) */
  phase: "idle" as "idle" | "connecting" | "ready" | "error",
  error: "",
  me: null as { uuid: string; name: string; role: string } | null,
  friends: [] as Friend[],
  blocked: [] as { uuid: string; name: string }[],
  /** uuid → loaded messages (oldest first) */
  chats: {} as Record<string, Message[]>,
  /** uuid → unread count */
  unread: {} as Record<string, number>,
  /** chat that is open on screen right now (no unread counting / toasts for it) */
  openChat: null as string | null,
  live: false,
});

type Session = { token: string; api: string };
let session: Session | null = null;

const pemBytes = (p: string) => Uint8Array.from(atob(p.replace(/-----[^-]+-----|\s/g, "")), (c) => c.charCodeAt(0));

/**
 * Stored session, or a fresh sign-in: Mojang's player certificate (from social.rs) signs a
 * one-time challenge from our server. The private key is only used here, in memory.
 */
async function getSession(fresh: boolean): Promise<Session> {
  const api = await socialApi();
  if (!fresh) {
    const token = await socialToken();
    if (token) return { token, api };
  }
  const cert = await socialCertificate();
  const ch = await (await fetch(api + "/auth/challenge", { method: "POST" })).json();
  const key = await crypto.subtle.importKey("pkcs8", pemBytes(cert.privateKey), { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" }, false, ["sign"]);
  const sig = new Uint8Array(await crypto.subtle.sign("RSASSA-PKCS1-v1_5", key, new TextEncoder().encode(ch.text)));
  const r = await fetch(api + "/auth/cert", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      uuid: cert.uuid,
      publicKey: cert.publicKey,
      expiresAt: cert.expiresAt,
      certSignature: cert.signature,
      nonce: ch.nonce,
      signature: btoa(String.fromCharCode(...sig)),
    }),
  });
  const data = await r.json().catch(() => ({}));
  if (!r.ok || !data.token) throw new SocialError(data.error ?? "login", data.message ?? `HTTP ${r.status}`);
  await socialStore(data.token);
  return { token: data.token, api };
}
let ws: WebSocket | null = null;
let pingTimer: ReturnType<typeof setInterval> | undefined;
let retry = 0;
let onOpenChat: ((uuid: string) => void) | null = null;

/** The Friends page registers itself so a toast's "Öffnen" can jump there. */
export function setChatOpener(fn: (uuid: string) => void) {
  onOpenChat = fn;
}

export class SocialError extends Error {
  constructor(public code: string, message: string) {
    super(message);
  }
}

/** One request to the server. A 401 means the stored session is gone: sign in again once. */
export async function api<T = any>(path: string, init: { method?: string; body?: unknown } = {}, again = true): Promise<T> {
  if (!session) session = await getSession(false);
  const r = await fetch(session.api + path, {
    method: init.method ?? (init.body ? "POST" : "GET"),
    headers: { Authorization: `Bearer ${session.token}`, "Content-Type": "application/json" },
    body: init.body ? JSON.stringify(init.body) : undefined,
  });
  if (r.status === 401 && again) {
    session = await getSession(true);
    return api(path, init, false);
  }
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new SocialError(data.error ?? "http", data.message ?? `HTTP ${r.status}`);
  return data as T;
}

/** Starts friends/chat once the player is signed in with Microsoft. Safe to call again. */
export async function startSocial() {
  if (social.phase === "connecting" || social.phase === "ready") return;
  social.phase = "connecting";
  social.error = "";
  try {
    social.me = await api("/me");
    await refreshFriends();
    connect();
    social.phase = "ready";
  } catch (e) {
    social.phase = "error";
    social.error = e instanceof Error ? e.message : String(e);
  }
}

export async function refreshFriends() {
  const r = await api<{ friends: Friend[]; blocked: { uuid: string; name: string }[] }>("/friends");
  social.friends = r.friends;
  social.blocked = r.blocked;
}

function connect() {
  if (!session) return;
  ws?.close();
  const url = session.api.replace(/^http/, "ws") + "/ws?token=" + encodeURIComponent(session.token);
  const sock = new WebSocket(url);
  ws = sock;
  sock.onopen = () => {
    social.live = true;
    retry = 0;
    clearInterval(pingTimer);
    // Keeps us "online" for friends; the server counts a player offline after 2 minutes.
    pingTimer = setInterval(() => sock.readyState === WebSocket.OPEN && sock.send("ping"), 45_000);
    void sendPresence();
  };
  sock.onmessage = (ev) => {
    if (ev.data === "pong") return;
    try {
      handle(JSON.parse(ev.data));
    } catch {
      /* not JSON: ignore */
    }
  };
  sock.onclose = () => {
    if (ws !== sock) return; // replaced on purpose
    social.live = false;
    clearInterval(pingTimer);
    // Reconnect with growing pauses (2 s, 4 s … max 60 s): wifi drops, PC sleeps, server deploys.
    const wait = Math.min(60_000, 2000 * 2 ** retry++);
    setTimeout(() => {
      if (ws === sock) {
        connect();
        void refreshFriends().catch(() => {});
      }
    }, wait);
  };
}

function nameOf(uuid: string) {
  return social.friends.find((f) => f.uuid === uuid)?.name ?? "?";
}

function handle(ev: any) {
  switch (ev.type) {
    case "message": {
      const m: Message = ev.message;
      const other = m.from === social.me?.uuid ? m.to : m.from;
      const list = social.chats[other];
      if (list && !list.some((x) => x.id === m.id)) list.push(m);
      if (m.from !== social.me?.uuid && social.openChat !== other) {
        social.unread[other] = (social.unread[other] ?? 0) + 1;
        const text = m.kind === "invite" ? t("{name} lädt dich in eine Welt ein", { name: ev.fromName }) : `${ev.fromName}: ${m.text}`;
        toast(text.length > 90 ? text.slice(0, 88) + " …" : text, "ok", onOpenChat ? { label: t("Öffnen"), run: () => onOpenChat?.(other) } : undefined);
      }
      break;
    }
    case "friend_request":
      toast(t("{name} will mit dir befreundet sein", { name: ev.from.name }), "ok", onOpenChat ? { label: t("Ansehen"), run: () => onOpenChat?.("") } : undefined);
      void refreshFriends();
      break;
    case "friends":
      void refreshFriends();
      break;
    case "presence": {
      const f = social.friends.find((x) => x.uuid === ev.uuid);
      if (f) {
        f.status = ev.status;
        f.detail = ev.detail;
        f.lastSeen = Date.now();
      }
      break;
    }
  }
}

/** Loads the last messages with a friend (once per session, the socket keeps it current). */
export async function openChat(uuid: string) {
  social.openChat = uuid;
  social.unread[uuid] = 0;
  if (!social.chats[uuid]) {
    const r = await api<{ messages: Message[] }>(`/messages/${uuid}`);
    social.chats[uuid] = r.messages;
  }
}

export async function loadOlder(uuid: string) {
  const list = social.chats[uuid];
  if (!list?.length) return false;
  const r = await api<{ messages: Message[] }>(`/messages/${uuid}?before=${list[0].id}`);
  list.unshift(...r.messages);
  return r.messages.length > 0;
}

export async function sendMessage(uuid: string, text: string) {
  const r = await api<{ message: Message }>(`/messages/${uuid}`, { body: { text } });
  const list = (social.chats[uuid] ??= []);
  if (!list.some((x) => x.id === r.message.id)) list.push(r.message);
}

export const addFriend = (name: string) => api<{ state: string; name?: string }>("/friends/request", { body: { name } });
export const acceptFriend = (uuid: string) => api("/friends/accept", { body: { uuid } });
export const removeFriend = (uuid: string) => api("/friends/remove", { body: { uuid } });
export const blockPlayer = (uuid: string) => api("/block", { body: { uuid } });
export const unblockPlayer = (uuid: string) => api("/unblock", { body: { uuid } });
export const reportPlayer = (uuid: string, reason: string, messageId?: number) => api("/report", { body: { uuid, reason, messageId } });
export const linkCode = () => api<{ code: string; expiresIn: number }>("/auth/link", { method: "POST" });

/** Deletes the social account (friends, messages) on the server. */
export async function deleteSocialAccount() {
  await api("/me", { method: "DELETE" });
  social.friends = [];
  social.chats = {};
  social.unread = {};
  social.phase = "idle";
  ws?.close();
  ws = null;
}

// ---- presence: what friends see next to your name ----

let presence = { status: "launcher", detail: "" };

/** Called by the main page whenever the running game changes. Sends only real changes. */
export function setPresence(status: "launcher" | "playing", detail = "") {
  if (presence.status === status && presence.detail === detail) return;
  presence = { status, detail };
  void sendPresence();
}

async function sendPresence() {
  if (!social.live) return;
  await api("/presence", { body: presence }).catch(() => {});
}

export const unreadTotal = () => Object.values(social.unread).reduce((a, b) => a + b, 0);
export const incomingCount = () => social.friends.filter((f) => f.state === "incoming").length;
export { nameOf };
