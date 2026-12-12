CREATE TABLE bookmarks (
  source_id  TEXT NOT NULL,
  entry_id   TEXT NOT NULL,
  title      TEXT NOT NULL,
  cover      TEXT,
  seen       REAL,
  latest     REAL,
  added_at   INTEGER NOT NULL,
  PRIMARY KEY (source_id, entry_id)
);
