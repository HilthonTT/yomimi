-- How many episodes Simkl was really sent as watched. After logging in, the whole list counts as
-- sent without being sent, so the first change to a title sends all of its watched episodes.
ALTER TABLE simkl_sync ADD COLUMN watched INTEGER NOT NULL DEFAULT 0;
