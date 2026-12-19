-- Kubiq social: accounts, friends, chat, reports. Apply with:
--   npx wrangler@4 d1 execute kubiq-social --remote --file schema.sql
-- Every statement is "IF NOT EXISTS", so running it again is safe.

-- One row per Minecraft account that signed in to Kubiq. uuid = Minecraft UUID without dashes.
CREATE TABLE IF NOT EXISTS users (
  uuid TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  name_lower TEXT NOT NULL,
  created INTEGER NOT NULL,
  last_seen INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'offline',   -- offline | launcher | playing
  detail TEXT NOT NULL DEFAULT '',          -- e.g. "Kubiq Client · 1.21.11"
  role TEXT NOT NULL DEFAULT 'user',        -- user | admin
  banned INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS users_name ON users(name_lower);

-- Sign-in sessions. Only the SHA-256 of the token is stored, so a leaked DB can't sign anyone in.
CREATE TABLE IF NOT EXISTS sessions (
  hash TEXT PRIMARY KEY,
  uuid TEXT NOT NULL,
  kind TEXT NOT NULL,                       -- launcher | web
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_uuid ON sessions(uuid);

-- Short codes the launcher shows to sign in on the website (valid 10 minutes, used once).
CREATE TABLE IF NOT EXISTS link_codes (
  code TEXT PRIMARY KEY,
  uuid TEXT NOT NULL,
  expires INTEGER NOT NULL
);

-- Friendships. a < b always (one row per pair). state: pending | accepted.
CREATE TABLE IF NOT EXISTS friends (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  state TEXT NOT NULL,
  requested_by TEXT NOT NULL,
  created INTEGER NOT NULL,
  PRIMARY KEY (a, b)
);
CREATE INDEX IF NOT EXISTS friends_b ON friends(b);

CREATE TABLE IF NOT EXISTS blocks (
  blocker TEXT NOT NULL,
  blocked TEXT NOT NULL,
  PRIMARY KEY (blocker, blocked)
);

-- Direct messages. kind: text | invite (data = JSON, e.g. {"address": "abc.e4mc.link"}).
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  from_uuid TEXT NOT NULL,
  to_uuid TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'text',
  body TEXT NOT NULL,
  data TEXT,
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS messages_pair ON messages(from_uuid, to_uuid, id);
CREATE INDEX IF NOT EXISTS messages_to ON messages(to_uuid, id);

CREATE TABLE IF NOT EXISTS reports (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  reporter TEXT NOT NULL,
  target TEXT NOT NULL,
  message_id INTEGER,
  reason TEXT NOT NULL,
  created INTEGER NOT NULL,
  handled INTEGER NOT NULL DEFAULT 0
);

-- One-time challenges for the certificate sign-in (valid 5 minutes, used once).
CREATE TABLE IF NOT EXISTS challenges (
  nonce TEXT PRIMARY KEY,
  expires INTEGER NOT NULL
);

-- News (phase 4): posts only admins write, comments from any signed-in player.
CREATE TABLE IF NOT EXISTS posts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  author TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL,
  tag TEXT NOT NULL DEFAULT 'news',         -- news | update | event
  pinned INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL,
  edited INTEGER NOT NULL DEFAULT 0
);
-- Cover picture per news post (webp/jpeg/png, at most 600 KB, already cropped by the admin page).
CREATE TABLE IF NOT EXISTS post_covers (
  post_id INTEGER PRIMARY KEY,
  mime TEXT NOT NULL,
  data BLOB NOT NULL,
  updated INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS comments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  post_id INTEGER NOT NULL,
  author TEXT NOT NULL,
  body TEXT NOT NULL,
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS comments_post ON comments(post_id, id);
-- reports.comment_id is added by migrate-news.sql (ALTER TABLE can't say IF NOT EXISTS).

-- Private counter: one number per day and thing, nothing about who it was. Filled by the
-- website's functions/ (downloads, launcher update checks), read by GET /admin/stats.
-- name: download_windows | download_linux | active_day | active_month | launcher_new | check_old
CREATE TABLE IF NOT EXISTS stats (
  day TEXT NOT NULL,                        -- "2026-12-19" (UTC)
  name TEXT NOT NULL,
  n INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, name)
);
