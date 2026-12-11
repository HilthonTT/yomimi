CREATE TABLE mal_ids (
  media_id INTEGER PRIMARY KEY,
  mal_id   INTEGER
);

CREATE TABLE mal_sync (
  media_id INTEGER PRIMARY KEY,
  status   TEXT NOT NULL,
  progress INTEGER NOT NULL,
  score    REAL
);
