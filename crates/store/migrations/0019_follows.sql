-- How a bookmark is checked from the command line. Bookmarks without a row are only listed.
CREATE TABLE follows (
  source_id     TEXT NOT NULL,
  entry_id      TEXT NOT NULL,
  start         REAL NOT NULL,              -- only chapters after this one count as new
  auto          INTEGER NOT NULL DEFAULT 1, -- download new chapters without naming the title
  backup_source TEXT,
  backup_entry  TEXT,
  backup_title  TEXT,
  backup_days   INTEGER NOT NULL DEFAULT 2, -- how long the main source gets before the backup is used
  PRIMARY KEY (source_id, entry_id)
);

-- Chapters that were queued, or that only the backup source has so far.
CREATE TABLE follow_chapters (
  source_id  TEXT NOT NULL,
  entry_id   TEXT NOT NULL,
  number     REAL NOT NULL,
  queued     INTEGER NOT NULL,
  first_seen INTEGER NOT NULL,
  PRIMARY KEY (source_id, entry_id, number)
);
