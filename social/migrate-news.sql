-- Run once (2026-12-13): reports can point at a news comment too.
ALTER TABLE reports ADD COLUMN comment_id INTEGER;
