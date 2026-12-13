-- 0.13.1: cover pictures for news posts.
CREATE TABLE IF NOT EXISTS post_covers (
  post_id INTEGER PRIMARY KEY,
  mime TEXT NOT NULL,
  data BLOB NOT NULL,
  updated INTEGER NOT NULL
);
ALTER TABLE posts ADD COLUMN summary TEXT NOT NULL DEFAULT '';
