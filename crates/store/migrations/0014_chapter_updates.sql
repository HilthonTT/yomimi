-- The newest chapter each source had at the last check, to tell what's new at the next one.
CREATE TABLE chapter_checks (
  source_id TEXT NOT NULL,
  entry_id  TEXT NOT NULL,
  newest    REAL NOT NULL,
  PRIMARY KEY (source_id, entry_id)
);

-- New chapters found by those checks, for the New chapters view.
CREATE TABLE chapter_updates (
  source_id     TEXT NOT NULL,
  entry_id      TEXT NOT NULL,
  media_id      INTEGER,                  -- NULL for a bookmark
  title         TEXT NOT NULL,
  cover         TEXT,
  number        REAL NOT NULL,
  chapter_title TEXT,
  found_at      INTEGER NOT NULL,
  PRIMARY KEY (source_id, entry_id, number)
);

CREATE INDEX chapter_updates_found ON chapter_updates(found_at);
