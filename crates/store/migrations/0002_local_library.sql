CREATE TABLE local_files (
  path       TEXT PRIMARY KEY,
  kind       TEXT NOT NULL,
  series_key TEXT NOT NULL,
  title      TEXT NOT NULL,
  season     INTEGER,
  media_id   INTEGER,
  unit       REAL,
  volume     REAL,
  size       INTEGER NOT NULL,
  mtime      INTEGER NOT NULL
);

CREATE INDEX local_files_media ON local_files(media_id, unit);
CREATE INDEX local_files_series ON local_files(kind, series_key);

CREATE TABLE local_matches (
  kind       TEXT NOT NULL,
  series_key TEXT NOT NULL,
  media_id   INTEGER,
  manual     INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (kind, series_key)
);
