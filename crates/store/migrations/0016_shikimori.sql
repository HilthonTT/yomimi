-- What was last sent to Shikimori for each title, to send only what changed.
CREATE TABLE shikimori_sync (
  media_id INTEGER PRIMARY KEY,
  status   TEXT NOT NULL,
  progress INTEGER NOT NULL,
  score    REAL
);
