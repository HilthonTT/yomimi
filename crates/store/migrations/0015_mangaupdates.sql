-- The MangaUpdates series of each manga. NULL when none was found.
CREATE TABLE mangaupdates_ids (
  media_id  INTEGER PRIMARY KEY,
  series_id INTEGER
);

-- What was last sent to MangaUpdates for each manga, to send only what changed.
CREATE TABLE mangaupdates_sync (
  media_id INTEGER PRIMARY KEY,
  status   TEXT NOT NULL,
  progress INTEGER NOT NULL,
  score    REAL
);
