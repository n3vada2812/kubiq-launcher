// Kubiq social server: accounts, friends, direct messages, presence, reports, news + comments.
// Runs as a Cloudflare Worker (free plan) with a D1 database (schema.sql) and one Durable
// Object "Hub" per player that holds their live WebSockets.
//
// Sign-in never sees a Minecraft or Microsoft token: the launcher signs a one-time challenge
// with the player key pair Mojang gives every account, and we check Mojang's signature on it
// (see "certificate sign-in" below).
//
// All answers are JSON. Errors: { error: "<code>", message: "<text>" } with a 4xx status.

import { DurableObject } from "cloudflare:workers";
import { clean } from "./filter";
import { PLAYER_CERT_KEYS } from "./mojang-keys";

interface Env {
  DB: D1Database;
  HUB: DurableObjectNamespace<Hub>;
}

type User = { uuid: string; name: string; role: string; banned: number };

const MAX_TEXT = 1000;
const MSG_PER_MINUTE = 20;
const ONLINE_MS = 120_000; // seen within 2 minutes = online

// ---------- small helpers ----------

const CORS = {
  // Bearer tokens, no cookies, so any origin is fine (launcher webview, website, game client).
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "Authorization, Content-Type",
  "Access-Control-Allow-Methods": "GET, POST, DELETE, OPTIONS",
};

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), { status, headers: { "Content-Type": "application/json", ...CORS } });
}

class HttpError extends Error {
  constructor(public status: number, public code: string, message: string) {
    super(message);
  }
}
const fail = (status: number, code: string, message: string): never => {
  throw new HttpError(status, code, message);
};

async function sha256(text: string): Promise<string> {
  const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function randomToken(bytes = 32): string {
  const a = crypto.getRandomValues(new Uint8Array(bytes));
  return btoa(String.fromCharCode(...a)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Friend rows store the pair sorted, so (a, b) is the same row as (b, a). */
const pair = (x: string, y: string): [string, string] => (x < y ? [x, y] : [y, x]);

async function body<T>(req: Request): Promise<T> {
  try {
    return (await req.json()) as T;
  } catch {
    return fail(400, "bad_json", "Request body is not JSON.");
  }
}

// ---------- auth ----------

async function userFromToken(env: Env, token: string | null): Promise<User> {
  if (!token) fail(401, "no_token", "Not signed in.");
  const row = await env.DB.prepare(
    "SELECT u.uuid, u.name, u.role, u.banned FROM sessions s JOIN users u ON u.uuid = s.uuid WHERE s.hash = ?",
  )
    .bind(await sha256(token!))
    .first<User>();
  if (!row) fail(401, "bad_token", "Session expired, sign in again.");
  if (row!.banned) fail(403, "banned", "This account is banned from Kubiq social features.");
  return row!;
}

function bearer(req: Request): string | null {
  const h = req.headers.get("Authorization") ?? "";
  return h.startsWith("Bearer ") ? h.slice(7) : null;
}

async function newSession(env: Env, uuid: string, kind: "launcher" | "web"): Promise<string> {
  const token = randomToken();
  await env.DB.prepare("INSERT INTO sessions (hash, uuid, kind, created) VALUES (?, ?, ?, ?)")
    .bind(await sha256(token), uuid, kind, Date.now())
    .run();
  return token;
}

// ---------- certificate sign-in ----------
// Mojang blocks Cloudflare (403 on every Mojang API), so the usual "hasJoined" check is out.
// Instead: Mojang's player certificate. Mojang signs (uuid, expiry, player public key) with
// one of its keys (mojang-keys.ts); the launcher signs our one-time challenge with the player
// private key. Both signatures check out = this really is the owner of that Minecraft account.

const b64 = (s: string) => Uint8Array.from(atob(s.replace(/-----[^-]+-----|\s/g, "")), (c) => c.charCodeAt(0));

/** Java's Instant.toEpochMilli for Mojang's "2026-12-14T10:11:12.123456Z" (extra digits cut, not rounded). */
function epochMillis(iso: string): number {
  const m = iso.match(/^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})(?:\.(\d+))?Z$/);
  if (!m) return NaN;
  return Date.parse(m[1] + "Z") + Number(((m[2] ?? "") + "000").slice(0, 3));
}

function uuidBytes(uuid: string): Uint8Array {
  return Uint8Array.from(uuid.match(/../g)!.map((h) => parseInt(h, 16)));
}

let mojangKeys: CryptoKey[] | null = null;
async function mojang(): Promise<CryptoKey[]> {
  mojangKeys ??= await Promise.all(
    PLAYER_CERT_KEYS.map((k) => crypto.subtle.importKey("spki", b64(k), { name: "RSASSA-PKCS1-v1_5", hash: "SHA-1" }, false, ["verify"])),
  );
  return mojangKeys;
}

/** POST /auth/challenge: one-time text the launcher signs. */
async function challenge(env: Env): Promise<Response> {
  const nonce = randomToken(24);
  await env.DB.prepare("DELETE FROM challenges WHERE expires < ?").bind(Date.now()).run();
  await env.DB.prepare("INSERT INTO challenges (nonce, expires) VALUES (?, ?)").bind(nonce, Date.now() + 300_000).run();
  return json({ nonce, text: `kubiq-social:${nonce}` });
}

/** Current Minecraft name for a UUID. Mojang itself is blocked, so public Mojang mirrors. */
async function lookupName(uuid: string): Promise<string | null> {
  const tries: [string, (j: any) => string | undefined][] = [
    [`https://playerdb.co/api/player/minecraft/${uuid}`, (j) => j?.data?.player?.username],
    [`https://mc-heads.net/minecraft/profile/${uuid}`, (j) => j?.name],
  ];
  for (const [url, pick] of tries) {
    try {
      const r = await fetch(url, { headers: { "User-Agent": "kubiq-social/1 (+https://kubiq-launcher.pages.dev)" } });
      if (r.ok) {
        const name = pick(await r.json());
        if (name && /^\w{3,16}$/.test(name)) return name;
      }
    } catch {
      /* next one */
    }
  }
  return null;
}

/** POST /auth/cert {uuid, publicKey, expiresAt, certSignature, nonce, signature}: sign-in. */
async function authCert(req: Request, env: Env): Promise<Response> {
  const b = await body<{ uuid: string; publicKey: string; expiresAt: string; certSignature: string; nonce: string; signature: string }>(req);
  const uuid = String(b.uuid ?? "").replace(/-/g, "").toLowerCase();
  if (!/^[0-9a-f]{32}$/.test(uuid)) fail(400, "bad_input", "Bad UUID.");
  // 1. Challenge exists and is used up now (no replays).
  const used = await env.DB.prepare("DELETE FROM challenges WHERE nonce = ? AND expires > ? RETURNING nonce").bind(b.nonce ?? "", Date.now()).first();
  if (!used) fail(401, "bad_challenge", "Sign-in took too long, try again.");
  // 2. Mojang signed this public key for this UUID, and it hasn't expired.
  const expires = epochMillis(String(b.expiresAt ?? ""));
  if (!(expires > Date.now())) fail(401, "bad_certificate", "Minecraft certificate expired.");
  const pub = b64(String(b.publicKey ?? ""));
  const signed = new Uint8Array(16 + 8 + pub.length);
  signed.set(uuidBytes(uuid), 0);
  new DataView(signed.buffer).setBigUint64(16, BigInt(expires));
  signed.set(pub, 24);
  const certSig = b64(String(b.certSignature ?? ""));
  let mojangOk = false;
  for (const k of await mojang()) {
    if (await crypto.subtle.verify("RSASSA-PKCS1-v1_5", k, certSig, signed)) mojangOk = true;
  }
  if (!mojangOk) fail(401, "bad_certificate", "Mojang's signature doesn't check out.");
  // 3. The launcher holds the matching private key.
  const playerKey = await crypto.subtle.importKey("spki", pub, { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" }, false, ["verify"]);
  const ok = await crypto.subtle.verify("RSASSA-PKCS1-v1_5", playerKey, b64(String(b.signature ?? "")), new TextEncoder().encode(`kubiq-social:${b.nonce}`));
  if (!ok) fail(401, "bad_signature", "Signature doesn't match.");
  // 4. Name from a Mojang mirror (never trusted from the client: nobody can take someone else's name).
  const existing = await env.DB.prepare("SELECT name FROM users WHERE uuid = ?").bind(uuid).first<{ name: string }>();
  const name = (await lookupName(uuid)) ?? existing?.name;
  if (!name) fail(503, "no_name", "Couldn't look up your Minecraft name right now, try again in a minute.");
  await env.DB.prepare(
    `INSERT INTO users (uuid, name, name_lower, created) VALUES (?, ?, ?, ?)
     ON CONFLICT(uuid) DO UPDATE SET name = excluded.name, name_lower = excluded.name_lower`,
  )
    .bind(uuid, name, name!.toLowerCase(), Date.now())
    .run();
  const user = await env.DB.prepare("SELECT uuid, name, role, banned FROM users WHERE uuid = ?").bind(uuid).first<User>();
  if (user!.banned) fail(403, "banned", "This account is banned from Kubiq social features.");
  return json({ token: await newSession(env, uuid, "launcher"), user: { uuid: user!.uuid, name: user!.name, role: user!.role } });
}

/** POST /auth/link: signed-in launcher gets a code to type on the website. */
async function linkStart(env: Env, me: User): Promise<Response> {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // no 0/O/1/I mix-ups
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  const code = [...bytes].map((b) => alphabet[b % alphabet.length]).join("");
  await env.DB.prepare("DELETE FROM link_codes WHERE uuid = ? OR expires < ?").bind(me.uuid, Date.now()).run();
  await env.DB.prepare("INSERT INTO link_codes (code, uuid, expires) VALUES (?, ?, ?)").bind(code, me.uuid, Date.now() + 600_000).run();
  return json({ code, expiresIn: 600 });
}

/** POST /auth/link/redeem {code}: the website trades the code for its own session. */
async function linkRedeem(req: Request, env: Env): Promise<Response> {
  const { code } = await body<{ code: string }>(req);
  const c = (code ?? "").toUpperCase().replace(/[^A-Z0-9]/g, "");
  const row = await env.DB.prepare("SELECT uuid, expires FROM link_codes WHERE code = ?").bind(c).first<{ uuid: string; expires: number }>();
  if (!row || row.expires < Date.now()) fail(400, "bad_code", "That code is wrong or expired. Get a new one in the launcher.");
  await env.DB.prepare("DELETE FROM link_codes WHERE code = ?").bind(c).run();
  const user = await env.DB.prepare("SELECT uuid, name, role, banned FROM users WHERE uuid = ?").bind(row!.uuid).first<User>();
  if (!user || user.banned) fail(403, "banned", "This account is banned from Kubiq social features.");
  return json({ token: await newSession(env, user!.uuid, "web"), user: { uuid: user!.uuid, name: user!.name, role: user!.role } });
}

// ---------- live push ----------

function hub(env: Env, uuid: string) {
  return env.HUB.get(env.HUB.idFromName(uuid));
}

/** Sends an event to every open connection of these players. Never fails the request. */
async function push(env: Env, uuids: string[], event: unknown): Promise<void> {
  await Promise.allSettled(uuids.map((u) => hub(env, u).push(JSON.stringify(event))));
}

async function friendUuids(env: Env, uuid: string): Promise<string[]> {
  const { results } = await env.DB.prepare(
    "SELECT CASE WHEN a = ?1 THEN b ELSE a END AS other FROM friends WHERE (a = ?1 OR b = ?1) AND state = 'accepted'",
  )
    .bind(uuid)
    .all<{ other: string }>();
  return results.map((r) => r.other);
}

// ---------- friends ----------

async function listFriends(env: Env, me: User): Promise<Response> {
  const { results } = await env.DB.prepare(
    `SELECT u.uuid, u.name, u.status, u.detail, u.last_seen, f.state, f.requested_by
     FROM friends f JOIN users u ON u.uuid = CASE WHEN f.a = ?1 THEN f.b ELSE f.a END
     WHERE f.a = ?1 OR f.b = ?1 ORDER BY u.name_lower`,
  )
    .bind(me.uuid)
    .all<{ uuid: string; name: string; status: string; detail: string; last_seen: number; state: string; requested_by: string }>();
  const now = Date.now();
  const friends = results.map((r) => {
    const online = r.state === "accepted" && now - r.last_seen < ONLINE_MS && r.status !== "offline";
    return {
      uuid: r.uuid,
      name: r.name,
      // pending friends don't see each other's status
      status: online ? r.status : "offline",
      detail: online ? r.detail : "",
      lastSeen: r.state === "accepted" ? r.last_seen : 0,
      state: r.state === "accepted" ? "friend" : r.requested_by === me.uuid ? "outgoing" : "incoming",
    };
  });
  const { results: blocked } = await env.DB.prepare(
    "SELECT u.uuid, u.name FROM blocks b JOIN users u ON u.uuid = b.blocked WHERE b.blocker = ?",
  )
    .bind(me.uuid)
    .all();
  return json({ friends, blocked });
}

async function isBlocked(env: Env, x: string, y: string): Promise<boolean> {
  const row = await env.DB.prepare("SELECT 1 FROM blocks WHERE (blocker = ? AND blocked = ?) OR (blocker = ? AND blocked = ?)")
    .bind(x, y, y, x)
    .first();
  return !!row;
}

async function friendRequest(req: Request, env: Env, me: User): Promise<Response> {
  const { name } = await body<{ name: string }>(req);
  const other = await env.DB.prepare("SELECT uuid, name FROM users WHERE name_lower = ? AND banned = 0")
    .bind((name ?? "").trim().toLowerCase())
    .first<{ uuid: string; name: string }>();
  if (!other) fail(404, "unknown_player", "This player doesn't use Kubiq yet (or the name is wrong).");
  if (other!.uuid === me.uuid) fail(400, "self", "You can't add yourself.");
  if (await isBlocked(env, me.uuid, other!.uuid)) fail(403, "blocked", "You can't add this player.");
  const [a, b] = pair(me.uuid, other!.uuid);
  const existing = await env.DB.prepare("SELECT state, requested_by FROM friends WHERE a = ? AND b = ?").bind(a, b).first<{ state: string; requested_by: string }>();
  if (existing?.state === "accepted") return json({ ok: true, state: "friend" });
  if (existing && existing.requested_by !== me.uuid) {
    // They already asked me: adding them back = accept.
    await env.DB.prepare("UPDATE friends SET state = 'accepted' WHERE a = ? AND b = ?").bind(a, b).run();
    await push(env, [other!.uuid, me.uuid], { type: "friends" });
    return json({ ok: true, state: "friend" });
  }
  if (!existing) {
    const count = await env.DB.prepare("SELECT COUNT(*) AS n FROM friends WHERE (a = ?1 OR b = ?1)").bind(me.uuid).first<{ n: number }>();
    if ((count?.n ?? 0) >= 500) fail(400, "too_many", "You have the maximum of 500 friends and requests.");
    await env.DB.prepare("INSERT INTO friends (a, b, state, requested_by, created) VALUES (?, ?, 'pending', ?, ?)").bind(a, b, me.uuid, Date.now()).run();
  }
  await push(env, [other!.uuid], { type: "friend_request", from: { uuid: me.uuid, name: me.name } });
  await push(env, [me.uuid], { type: "friends" });
  return json({ ok: true, state: "outgoing", name: other!.name });
}

async function friendAccept(req: Request, env: Env, me: User): Promise<Response> {
  const { uuid } = await body<{ uuid: string }>(req);
  const [a, b] = pair(me.uuid, uuid);
  const r = await env.DB.prepare("UPDATE friends SET state = 'accepted' WHERE a = ? AND b = ? AND state = 'pending' AND requested_by != ?")
    .bind(a, b, me.uuid)
    .run();
  if (!r.meta.changes) fail(404, "no_request", "No friend request from this player.");
  await push(env, [uuid, me.uuid], { type: "friends" });
  return json({ ok: true });
}

/** Removes a friend, or declines / cancels a request. */
async function friendRemove(req: Request, env: Env, me: User): Promise<Response> {
  const { uuid } = await body<{ uuid: string }>(req);
  const [a, b] = pair(me.uuid, uuid);
  await env.DB.prepare("DELETE FROM friends WHERE a = ? AND b = ?").bind(a, b).run();
  await push(env, [uuid, me.uuid], { type: "friends" });
  return json({ ok: true });
}

async function block(req: Request, env: Env, me: User, on: boolean): Promise<Response> {
  const { uuid } = await body<{ uuid: string }>(req);
  if (on) {
    await env.DB.prepare("INSERT OR IGNORE INTO blocks (blocker, blocked) VALUES (?, ?)").bind(me.uuid, uuid).run();
    const [a, b] = pair(me.uuid, uuid);
    await env.DB.prepare("DELETE FROM friends WHERE a = ? AND b = ?").bind(a, b).run();
    await push(env, [uuid], { type: "friends" });
  } else {
    await env.DB.prepare("DELETE FROM blocks WHERE blocker = ? AND blocked = ?").bind(me.uuid, uuid).run();
  }
  await push(env, [me.uuid], { type: "friends" });
  return json({ ok: true });
}

// ---------- messages ----------

async function areFriends(env: Env, x: string, y: string): Promise<boolean> {
  const [a, b] = pair(x, y);
  return !!(await env.DB.prepare("SELECT 1 FROM friends WHERE a = ? AND b = ? AND state = 'accepted'").bind(a, b).first());
}

type MsgRow = { id: number; from_uuid: string; to_uuid: string; kind: string; body: string; data: string | null; created: number };
const msgOut = (m: MsgRow) => ({
  id: m.id,
  from: m.from_uuid,
  to: m.to_uuid,
  kind: m.kind,
  text: m.body,
  data: m.data ? JSON.parse(m.data) : null,
  created: m.created,
});

async function history(url: URL, env: Env, me: User, other: string): Promise<Response> {
  const before = Number(url.searchParams.get("before")) || Number.MAX_SAFE_INTEGER;
  const { results } = await env.DB.prepare(
    `SELECT * FROM messages WHERE ((from_uuid = ?1 AND to_uuid = ?2) OR (from_uuid = ?2 AND to_uuid = ?1)) AND id < ?3
     ORDER BY id DESC LIMIT 50`,
  )
    .bind(me.uuid, other, before)
    .all<MsgRow>();
  return json({ messages: results.reverse().map(msgOut) });
}

async function send(req: Request, env: Env, me: User, other: string): Promise<Response> {
  const { text, kind = "text", data } = await body<{ text: string; kind?: string; data?: { address?: string } }>(req);
  if (!(await areFriends(env, me.uuid, other))) fail(403, "not_friends", "You can only message friends.");
  if (await isBlocked(env, me.uuid, other)) fail(403, "blocked", "You can't message this player.");
  if (kind !== "text" && kind !== "invite") fail(400, "bad_kind", "Unknown message kind.");
  let stored: string | null = null;
  if (kind === "invite") {
    // World invites carry an address the friend's client joins. Only e4mc addresses for now,
    // so an invite can never point a friend at some random server.
    const address = String(data?.address ?? "");
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)*\.e4mc\.link(:\d{1,5})?$/i.test(address)) fail(400, "bad_address", "Invites need an e4mc address.");
    stored = JSON.stringify({ address });
  }
  const t = String(text ?? "").trim();
  if (!t || t.length > MAX_TEXT) fail(400, "bad_text", `Messages need 1 to ${MAX_TEXT} characters.`);
  const recent = await env.DB.prepare("SELECT COUNT(*) AS n FROM messages WHERE from_uuid = ? AND created > ?")
    .bind(me.uuid, Date.now() - 60_000)
    .first<{ n: number }>();
  if ((recent?.n ?? 0) >= MSG_PER_MINUTE) fail(429, "slow_down", "Slow down a bit, too many messages.");
  const row = await env.DB.prepare("INSERT INTO messages (from_uuid, to_uuid, kind, body, data, created) VALUES (?, ?, ?, ?, ?, ?) RETURNING *")
    .bind(me.uuid, other, kind, clean(t), stored, Date.now())
    .first<MsgRow>();
  const out = msgOut(row!);
  await push(env, [other, me.uuid], { type: "message", message: out, fromName: me.name });
  return json({ message: out });
}

// ---------- presence ----------

async function presence(req: Request, env: Env, me: User): Promise<Response> {
  const { status, detail = "" } = await body<{ status: string; detail?: string }>(req);
  if (!["launcher", "playing", "web", "offline"].includes(status)) fail(400, "bad_status", "Unknown status.");
  const d = String(detail).slice(0, 80);
  await env.DB.prepare("UPDATE users SET status = ?, detail = ?, last_seen = ? WHERE uuid = ?").bind(status, d, Date.now(), me.uuid).run();
  await push(env, await friendUuids(env, me.uuid), { type: "presence", uuid: me.uuid, status, detail: d });
  return json({ ok: true });
}

// ---------- reports, account, admin ----------

async function report(req: Request, env: Env, me: User): Promise<Response> {
  const { uuid, messageId, commentId, reason } = await body<{ uuid: string; messageId?: number; commentId?: number; reason: string }>(req);
  const r = String(reason ?? "").trim().slice(0, 500);
  if (!uuid || !r) fail(400, "bad_input", "Say what happened.");
  await env.DB.prepare("INSERT INTO reports (reporter, target, message_id, comment_id, reason, created) VALUES (?, ?, ?, ?, ?, ?)")
    .bind(me.uuid, uuid, messageId ?? null, commentId ?? null, r, Date.now())
    .run();
  return json({ ok: true });
}

/** DELETE /me: removes the account and everything tied to it. */
async function deleteMe(env: Env, me: User): Promise<Response> {
  const friends = await friendUuids(env, me.uuid);
  await env.DB.batch([
    env.DB.prepare("DELETE FROM messages WHERE from_uuid = ?1 OR to_uuid = ?1").bind(me.uuid),
    env.DB.prepare("DELETE FROM friends WHERE a = ?1 OR b = ?1").bind(me.uuid),
    env.DB.prepare("DELETE FROM blocks WHERE blocker = ?1 OR blocked = ?1").bind(me.uuid),
    env.DB.prepare("DELETE FROM link_codes WHERE uuid = ?").bind(me.uuid),
    env.DB.prepare("DELETE FROM sessions WHERE uuid = ?").bind(me.uuid),
    env.DB.prepare("DELETE FROM reports WHERE reporter = ?").bind(me.uuid),
    env.DB.prepare("DELETE FROM comments WHERE author = ?").bind(me.uuid),
    env.DB.prepare("DELETE FROM users WHERE uuid = ?").bind(me.uuid),
  ]);
  await push(env, friends, { type: "friends" });
  return json({ ok: true });
}

async function adminReports(env: Env): Promise<Response> {
  const { results } = await env.DB.prepare(
    `SELECT r.*, ru.name AS reporter_name, tu.name AS target_name, m.body AS message, c.body AS comment, c.post_id AS post_id
     FROM reports r LEFT JOIN users ru ON ru.uuid = r.reporter LEFT JOIN users tu ON tu.uuid = r.target
     LEFT JOIN messages m ON m.id = r.message_id LEFT JOIN comments c ON c.id = r.comment_id
     WHERE r.handled = 0 ORDER BY r.id DESC LIMIT 100`,
  ).all();
  return json({ reports: results });
}

async function adminBan(req: Request, env: Env, on: boolean): Promise<Response> {
  const { uuid, reportId } = await body<{ uuid: string; reportId?: number }>(req);
  await env.DB.prepare("UPDATE users SET banned = ? WHERE uuid = ?").bind(on ? 1 : 0, uuid).run();
  if (on) await env.DB.prepare("DELETE FROM sessions WHERE uuid = ?").bind(uuid).run();
  if (reportId) await env.DB.prepare("UPDATE reports SET handled = 1 WHERE id = ?").bind(reportId).run();
  return json({ ok: true });
}

// ---------- news (phase 4) ----------
// Posts are written by admins only (the owner posts updates), anyone signed in can comment.
// Bodies are plain text: the website and the launcher render paragraphs, "- " lists and links
// themselves and never insert HTML, so a post or comment can't inject markup.

const COMMENT_MAX = 1000;
const COMMENTS_PER_MINUTE = 5;
const TAGS = ["news", "update", "event"];

type PostRow = { id: number; author: string; author_name: string | null; title: string; summary: string | null; body: string; tag: string; pinned: number; created: number; edited: number; comments?: number; cover_v: number | null };
const postOut = (p: PostRow) => ({
  id: p.id,
  title: p.title,
  summary: p.summary ?? "",
  body: p.body,
  tag: p.tag,
  pinned: !!p.pinned,
  created: p.created,
  edited: p.edited || null,
  author: { uuid: p.author, name: p.author_name ?? "Kubiq" },
  comments: p.comments ?? 0,
  // Path of the cover picture on this server (the ?v changes when it's replaced, so caches stay right).
  cover: p.cover_v ? `/news/${p.id}/cover?v=${p.cover_v}` : null,
});

// Cover pictures live in their own table so the post list stays light. The admin page already
// crops + shrinks them to 1280x720 webp in the browser; the server only checks type and size.
const COVER_MAX = 600 * 1024;
const COVER_TYPES: Record<string, (b: Uint8Array) => boolean> = {
  "image/webp": (b) => b[0] === 0x52 && b[1] === 0x49 && b[2] === 0x46 && b[3] === 0x46 && b[8] === 0x57 && b[9] === 0x45,
  "image/jpeg": (b) => b[0] === 0xff && b[1] === 0xd8,
  "image/png": (b) => b[0] === 0x89 && b[1] === 0x50 && b[2] === 0x4e && b[3] === 0x47,
};

// cover: undefined = leave as is, null = remove, "data:image/...;base64,..." = replace.
// Checked before the post is written, so a bad picture never leaves a half-saved post behind.
type Cover = undefined | null | { mime: string; bytes: Uint8Array };
function parseCover(cover: unknown): Cover {
  if (cover === undefined || cover === null) return cover;
  const m = /^data:(image\/(?:webp|jpeg|png));base64,([A-Za-z0-9+/=]+)$/.exec(String(cover));
  if (!m) fail(400, "bad_cover", "Cover pictures must be webp, jpeg or png.");
  const bin = atob(m![2]);
  if (bin.length > COVER_MAX) fail(400, "cover_too_big", "That picture is too big (600 KB max).");
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  if (!COVER_TYPES[m![1]](bytes)) fail(400, "bad_cover", "That file isn't really a picture.");
  return { mime: m![1], bytes };
}

async function saveCover(env: Env, id: number, cover: Cover) {
  if (cover === undefined) return;
  if (cover === null) {
    await env.DB.prepare("DELETE FROM post_covers WHERE post_id = ?").bind(id).run();
    return;
  }
  await env.DB.prepare("INSERT OR REPLACE INTO post_covers (post_id, mime, data, updated) VALUES (?, ?, ?, ?)")
    .bind(id, cover.mime, cover.bytes, Date.now())
    .run();
}

async function newsCover(env: Env, id: number): Promise<Response> {
  const row = await env.DB.prepare("SELECT mime, data FROM post_covers WHERE post_id = ?").bind(id).first<{ mime: string; data: ArrayBuffer | number[] }>();
  if (!row) return new Response("not found", { status: 404, headers: CORS });
  const bytes = row.data instanceof ArrayBuffer ? new Uint8Array(row.data) : Uint8Array.from(row.data);
  return new Response(bytes, {
    headers: {
      "Content-Type": row.mime,
      // The URL carries ?v=<updated>, so a new picture gets a new URL and this can be cached long.
      "Cache-Control": "public, max-age=31536000, immutable",
      "X-Content-Type-Options": "nosniff",
      ...CORS,
    },
  });
}

async function newsList(url: URL, env: Env): Promise<Response> {
  const before = Number(url.searchParams.get("before")) || Number.MAX_SAFE_INTEGER;
  const { results } = await env.DB.prepare(
    `SELECT p.*, u.name AS author_name, (SELECT COUNT(*) FROM comments c WHERE c.post_id = p.id) AS comments, pc.updated AS cover_v
     FROM posts p LEFT JOIN users u ON u.uuid = p.author LEFT JOIN post_covers pc ON pc.post_id = p.id WHERE p.id < ? ORDER BY p.pinned DESC, p.id DESC LIMIT 30`,
  )
    .bind(before)
    .all<PostRow>();
  return json({ posts: results.map(postOut) });
}

async function newsGet(env: Env, id: number): Promise<Response> {
  const post = await env.DB.prepare(
    `SELECT p.*, u.name AS author_name, (SELECT COUNT(*) FROM comments c WHERE c.post_id = p.id) AS comments, pc.updated AS cover_v
     FROM posts p LEFT JOIN users u ON u.uuid = p.author LEFT JOIN post_covers pc ON pc.post_id = p.id WHERE p.id = ?`,
  )
    .bind(id)
    .first<PostRow>();
  if (!post) fail(404, "no_post", "That post doesn't exist (anymore).");
  const { results } = await env.DB.prepare(
    `SELECT c.id, c.author, u.name AS name, u.role AS role, c.body, c.created FROM comments c
     LEFT JOIN users u ON u.uuid = c.author WHERE c.post_id = ? ORDER BY c.id LIMIT 500`,
  )
    .bind(id)
    .all<{ id: number; author: string; name: string | null; role: string | null; body: string; created: number }>();
  return json({
    post: postOut(post!),
    comments: results.map((c) => ({ id: c.id, author: { uuid: c.author, name: c.name ?? "?", admin: c.role === "admin" }, text: c.body, created: c.created })),
  });
}

function postInput(b: { title?: string; summary?: string; body?: string; tag?: string; pinned?: boolean; cover?: string | null }) {
  const title = String(b.title ?? "").trim();
  const text = String(b.body ?? "").trim();
  if (!title || title.length > 120) fail(400, "bad_title", "Titles need 1 to 120 characters.");
  if (!text || text.length > 20000) fail(400, "bad_body", "Posts need 1 to 20000 characters.");
  // One or two sentences for the news cards; empty = the cards use the first paragraph.
  const summary = String(b.summary ?? "").trim();
  if (summary.length > 220) fail(400, "bad_summary", "Keep the summary under 220 characters.");
  const tag = TAGS.includes(String(b.tag)) ? String(b.tag) : "news";
  return { title, summary, text, tag, pinned: b.pinned ? 1 : 0, cover: parseCover(b.cover) };
}

async function newsCreate(req: Request, env: Env, me: User): Promise<Response> {
  const p = postInput(await body(req));
  const row = await env.DB.prepare("INSERT INTO posts (author, title, summary, body, tag, pinned, created) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id")
    .bind(me.uuid, p.title, p.summary, p.text, p.tag, p.pinned, Date.now())
    .first<{ id: number }>();
  await saveCover(env, row!.id, p.cover);
  return newsGet(env, row!.id);
}

async function newsEdit(req: Request, env: Env, id: number): Promise<Response> {
  const p = postInput(await body(req));
  await env.DB.prepare("UPDATE posts SET title = ?, summary = ?, body = ?, tag = ?, pinned = ?, edited = ? WHERE id = ?")
    .bind(p.title, p.summary, p.text, p.tag, p.pinned, Date.now(), id)
    .run();
  await saveCover(env, id, p.cover);
  return newsGet(env, id);
}

async function newsDelete(env: Env, id: number): Promise<Response> {
  await env.DB.batch([
    env.DB.prepare("DELETE FROM comments WHERE post_id = ?").bind(id),
    env.DB.prepare("DELETE FROM post_covers WHERE post_id = ?").bind(id),
    env.DB.prepare("DELETE FROM posts WHERE id = ?").bind(id),
  ]);
  return json({ ok: true });
}

async function commentAdd(req: Request, env: Env, me: User, postId: number): Promise<Response> {
  const { text } = await body<{ text: string }>(req);
  const t = String(text ?? "").trim();
  if (!t || t.length > COMMENT_MAX) fail(400, "bad_text", `Comments need 1 to ${COMMENT_MAX} characters.`);
  if (!(await env.DB.prepare("SELECT 1 FROM posts WHERE id = ?").bind(postId).first())) fail(404, "no_post", "That post doesn't exist (anymore).");
  const recent = await env.DB.prepare("SELECT COUNT(*) AS n FROM comments WHERE author = ? AND created > ?")
    .bind(me.uuid, Date.now() - 60_000)
    .first<{ n: number }>();
  if ((recent?.n ?? 0) >= COMMENTS_PER_MINUTE) fail(429, "slow_down", "Slow down a bit, too many comments.");
  const row = await env.DB.prepare("INSERT INTO comments (post_id, author, body, created) VALUES (?, ?, ?, ?) RETURNING id, created")
    .bind(postId, me.uuid, clean(t), Date.now())
    .first<{ id: number; created: number }>();
  return json({ comment: { id: row!.id, author: { uuid: me.uuid, name: me.name, admin: me.role === "admin" }, text: clean(t), created: row!.created } });
}

/** Authors can delete their own comments, admins any. */
async function commentDelete(env: Env, me: User, id: number): Promise<Response> {
  const c = await env.DB.prepare("SELECT author FROM comments WHERE id = ?").bind(id).first<{ author: string }>();
  if (!c) return json({ ok: true });
  if (c.author !== me.uuid && me.role !== "admin") fail(403, "not_yours", "You can only delete your own comments.");
  await env.DB.prepare("DELETE FROM comments WHERE id = ?").bind(id).run();
  return json({ ok: true });
}

async function adminHandled(req: Request, env: Env): Promise<Response> {
  const { reportId } = await body<{ reportId: number }>(req);
  await env.DB.prepare("UPDATE reports SET handled = 1 WHERE id = ?").bind(reportId).run();
  return json({ ok: true });
}

/** Finds players by name for the admin page (ban without a report, or unban). */
async function adminUsers(url: URL, env: Env): Promise<Response> {
  const q = (url.searchParams.get("q") ?? "").toLowerCase().replace(/[%_]/g, "");
  const { results } = await env.DB.prepare(
    "SELECT uuid, name, role, banned, created, last_seen FROM users WHERE name_lower LIKE ? ORDER BY banned DESC, name_lower LIMIT 50",
  )
    .bind(q + "%")
    .all();
  return json({ users: results });
}

/** GET /admin/stats: the private counter (see migrate-stats.sql) plus friends accounts. */
async function adminStats(env: Env): Promise<Response> {
  const [totals, days, months, users] = await env.DB.batch([
    env.DB.prepare("SELECT name, SUM(n) AS n FROM stats GROUP BY name"),
    env.DB.prepare("SELECT day, name, n FROM stats WHERE day > date('now', '-30 days') ORDER BY day DESC"),
    env.DB.prepare("SELECT substr(day, 1, 7) AS month, name, SUM(n) AS n FROM stats GROUP BY month, name ORDER BY month DESC LIMIT 72"),
    env.DB.prepare("SELECT COUNT(*) AS n FROM users"),
  ]);
  return json({ totals: totals.results, days: days.results, months: months.results, accounts: (users.results[0] as { n: number }).n });
}

// ---------- router ----------

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    if (req.method === "OPTIONS") return new Response(null, { headers: CORS });
    const url = new URL(req.url);
    const p = url.pathname;
    const m = req.method;
    try {
      if (p === "/" ) return json({ name: "kubiq-social", ok: true });
      if (p === "/auth/challenge" && m === "POST") return await challenge(env);
      if (p === "/auth/cert" && m === "POST") return await authCert(req, env);
      if (p === "/auth/link/redeem" && m === "POST") return await linkRedeem(req, env);
      // News can be read without signing in (website visitors, launcher without social).
      const post = p.match(/^\/news\/(\d+)$/);
      if (p === "/news" && m === "GET") return await newsList(url, env);
      if (post && m === "GET") return await newsGet(env, Number(post[1]));
      const cover = p.match(/^\/news\/(\d+)\/cover$/);
      if (cover && (m === "GET" || m === "HEAD")) return await newsCover(env, Number(cover[1]));

      // WebSocket: token in the query because browsers can't set headers on WebSockets.
      if (p === "/ws") {
        if (req.headers.get("Upgrade") !== "websocket") fail(426, "upgrade", "WebSocket only.");
        const me = await userFromToken(env, url.searchParams.get("token"));
        // via=web: the website tab. Someone only on the website shows as "web", not "in the launcher".
        const via = url.searchParams.get("via") === "web" ? "web" : "launcher";
        return hub(env, me.uuid).fetch(new Request(`https://hub/connect?uuid=${me.uuid}&via=${via}`, req));
      }

      const me = await userFromToken(env, bearer(req));
      if (p === "/me" && m === "GET") return json({ uuid: me.uuid, name: me.name, role: me.role });
      if (p === "/me" && m === "DELETE") return await deleteMe(env, me);
      if (p === "/auth/link" && m === "POST") return await linkStart(env, me);
      if (p === "/auth/logout" && m === "POST") {
        await env.DB.prepare("DELETE FROM sessions WHERE hash = ?").bind(await sha256(bearer(req)!)).run();
        return json({ ok: true });
      }
      if (p === "/friends" && m === "GET") return await listFriends(env, me);
      if (p === "/friends/request" && m === "POST") return await friendRequest(req, env, me);
      if (p === "/friends/accept" && m === "POST") return await friendAccept(req, env, me);
      if (p === "/friends/remove" && m === "POST") return await friendRemove(req, env, me);
      if (p === "/block" && m === "POST") return await block(req, env, me, true);
      if (p === "/unblock" && m === "POST") return await block(req, env, me, false);
      if (p === "/presence" && m === "POST") return await presence(req, env, me);
      if (p === "/report" && m === "POST") return await report(req, env, me);
      const chat = p.match(/^\/messages\/([0-9a-f]{32})$/);
      if (chat && m === "GET") return await history(url, env, me, chat[1]);
      if (chat && m === "POST") return await send(req, env, me, chat[1]);

      const comments = p.match(/^\/news\/(\d+)\/comments$/);
      if (comments && m === "POST") return await commentAdd(req, env, me, Number(comments[1]));
      const comment = p.match(/^\/comments\/(\d+)$/);
      if (comment && m === "DELETE") return await commentDelete(env, me, Number(comment[1]));
      if ((p === "/news" && m === "POST") || (post && (m === "POST" || m === "DELETE"))) {
        if (me.role !== "admin") fail(403, "admin_only", "Only admins write news.");
        if (p === "/news") return await newsCreate(req, env, me);
        return m === "DELETE" ? await newsDelete(env, Number(post![1])) : await newsEdit(req, env, Number(post![1]));
      }

      if (p.startsWith("/admin/")) {
        if (me.role !== "admin") fail(403, "admin_only", "Admins only.");
        if (p === "/admin/reports" && m === "GET") return await adminReports(env);
        if (p === "/admin/ban" && m === "POST") return await adminBan(req, env, true);
        if (p === "/admin/unban" && m === "POST") return await adminBan(req, env, false);
        if (p === "/admin/handled" && m === "POST") return await adminHandled(req, env);
        if (p === "/admin/users" && m === "GET") return await adminUsers(url, env);
        if (p === "/admin/stats" && m === "GET") return await adminStats(env);
      }
      return fail(404, "not_found", "No such endpoint.");
    } catch (e) {
      if (e instanceof HttpError) return json({ error: e.code, message: e.message }, e.status);
      console.error(e);
      return json({ error: "server", message: "Something went wrong on our side." }, 500);
    }
  },
};

// ---------- Hub: one per player ----------

/**
 * Holds a player's open WebSockets (launcher, website tab, game client) and forwards events
 * to all of them. Uses hibernation, so idle sockets cost nothing on the free plan.
 * Clients send "ping" every ~45 s; that keeps them counted as online.
 */
export class Hub extends DurableObject<Env> {
  async fetch(req: Request): Promise<Response> {
    const q = new URL(req.url).searchParams;
    const uuid = q.get("uuid")!;
    const via = q.get("via") === "web" ? "web" : "launcher";
    const [client, server] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ uuid, via });
    await this.seen(uuid, true, via);
    return new Response(null, { status: 101, webSocket: client });
  }

  /** Called by the Worker to deliver an event to every connection of this player. */
  async push(event: string): Promise<void> {
    for (const ws of this.ctx.getWebSockets()) {
      try {
        ws.send(event);
      } catch {
        /* closing socket: ignore */
      }
    }
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    if (message === "ping") {
      ws.send("pong");
      const { uuid, via } = ws.deserializeAttachment() as { uuid: string; via?: string };
      await this.seen(uuid, false, via);
    }
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    const { uuid } = ws.deserializeAttachment() as { uuid: string };
    // Last connection gone: offline for friends.
    if (this.ctx.getWebSockets().filter((s) => s !== ws).length === 0) {
      await this.env.DB.prepare("UPDATE users SET status = 'offline', detail = '' WHERE uuid = ?").bind(uuid).run();
      const { results } = await this.env.DB.prepare(
        "SELECT CASE WHEN a = ?1 THEN b ELSE a END AS other FROM friends WHERE (a = ?1 OR b = ?1) AND state = 'accepted'",
      )
        .bind(uuid)
        .all<{ other: string }>();
      const ev = JSON.stringify({ type: "presence", uuid, status: "offline", detail: "" });
      await Promise.allSettled(results.map((r) => this.env.HUB.get(this.env.HUB.idFromName(r.other)).push(ev)));
    }
  }

  /** Updates last_seen, at most once a minute (pings come every 45 s). */
  private async seen(uuid: string, force: boolean, via = "launcher"): Promise<void> {
    const last = ((await this.ctx.storage.get<number>("seen")) ?? 0) as number;
    const now = Date.now();
    if (!force && now - last < 60_000) return;
    await this.ctx.storage.put("seen", now);
    await this.env.DB.prepare("UPDATE users SET last_seen = ?1, status = CASE WHEN status = 'offline' THEN ?2 WHEN status = 'web' AND ?2 = 'launcher' THEN 'launcher' ELSE status END WHERE uuid = ?3")
      .bind(now, via, uuid)
      .run();
    if (force) {
      const u = await this.env.DB.prepare("SELECT status, detail FROM users WHERE uuid = ?").bind(uuid).first<{ status: string; detail: string }>();
      const { results } = await this.env.DB.prepare(
        "SELECT CASE WHEN a = ?1 THEN b ELSE a END AS other FROM friends WHERE (a = ?1 OR b = ?1) AND state = 'accepted'",
      )
        .bind(uuid)
        .all<{ other: string }>();
      const ev = JSON.stringify({ type: "presence", uuid, status: u?.status ?? via, detail: u?.detail ?? "" });
      await Promise.allSettled(results.map((r) => this.env.HUB.get(this.env.HUB.idFromName(r.other)).push(ev)));
    }
  }
}
