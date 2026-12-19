-- Private counter: one number per day and thing, nothing about who it was. Filled by the
-- website's functions/ (downloads, launcher update checks), read by GET /admin/stats.
-- name: download_windows | download_linux | active_day | active_month | launcher_new | check_old
CREATE TABLE IF NOT EXISTS stats (
  day TEXT NOT NULL,                        -- "2026-12-19" (UTC)
  name TEXT NOT NULL,
  n INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, name)
);
