CREATE TABLE media (
  id          INTEGER PRIMARY KEY,         -- AniList ID
  kind        TEXT NOT NULL CHECK (kind IN ('anime','manga')),
  title       TEXT NOT NULL,
  summary     TEXT NOT NULL,               -- MediaSummary as JSON
  details     TEXT,                        -- MediaDetails as JSON, for offline mode
  cover_url   TEXT,
  banner_url  TEXT,
  total_units INTEGER,                     -- episodes or chapters
  updated_at  INTEGER NOT NULL
);

CREATE TABLE library (
  media_id    INTEGER PRIMARY KEY REFERENCES media(id),
  status      TEXT NOT NULL,               -- CURRENT, PLANNING, COMPLETED, PAUSED, DROPPED, REPEATING
  progress    REAL NOT NULL DEFAULT 0,     -- episode/chapter number
  position_s  REAL,                        -- seconds into current episode / page index
  score       REAL,
  synced      INTEGER NOT NULL DEFAULT 0,
  updated_at  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE downloads (
  id          TEXT PRIMARY KEY,
  media_id    INTEGER REFERENCES media(id),
  title       TEXT NOT NULL,
  unit        REAL NOT NULL,               -- episode or chapter
  source_id   TEXT,
  chapter_id  TEXT,
  path        TEXT NOT NULL,
  state       TEXT NOT NULL,               -- queued, active, done, failed
  bytes_done  INTEGER DEFAULT 0,           -- pages done for manga
  bytes_total INTEGER,
  error       TEXT,
  created_at  INTEGER NOT NULL
);

CREATE TABLE extensions (
  id      TEXT PRIMARY KEY,
  kind    TEXT NOT NULL,
  version TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Which source entry a media maps to, so the details page remembers the user's pick.
CREATE TABLE source_links (
  media_id    INTEGER NOT NULL,
  source_id   TEXT NOT NULL,
  entry_id    TEXT NOT NULL,
  entry_title TEXT NOT NULL,
  PRIMARY KEY (media_id, source_id)
);

CREATE TABLE reader_prefs (
  media_id INTEGER PRIMARY KEY,
  prefs    TEXT NOT NULL
);

CREATE TABLE torrents (
  info_hash TEXT PRIMARY KEY,
  media_id  INTEGER,
  episode   REAL,
  added_at  INTEGER NOT NULL
);

CREATE INDEX library_status ON library(status);
CREATE INDEX downloads_media ON downloads(media_id, unit);
