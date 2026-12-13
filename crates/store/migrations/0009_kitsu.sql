CREATE TABLE kitsu_ids (
  media_id INTEGER PRIMARY KEY,
  kitsu_id TEXT
);

CREATE TABLE kitsu_sync (
  media_id INTEGER PRIMARY KEY,
  status   TEXT NOT NULL,
  progress INTEGER NOT NULL,
  score    REAL
);
