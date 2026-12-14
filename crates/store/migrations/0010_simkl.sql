-- What was last sent to Simkl for each anime, to send only what changed.
CREATE TABLE simkl_sync (
  media_id INTEGER PRIMARY KEY,
  status   TEXT NOT NULL,
  progress INTEGER NOT NULL,
  score    REAL
);
