CREATE TABLE history (
  media_id   INTEGER PRIMARY KEY REFERENCES media(id),
  unit       REAL NOT NULL,
  position   REAL,
  total      REAL,
  updated_at INTEGER NOT NULL
);

CREATE INDEX history_updated ON history(updated_at DESC);
