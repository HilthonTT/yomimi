CREATE TABLE auto_rules (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  media_id   INTEGER NOT NULL UNIQUE,
  rule       TEXT NOT NULL
);

CREATE TABLE auto_history (
  media_id   INTEGER NOT NULL,
  episode    REAL NOT NULL,
  title      TEXT NOT NULL,
  at         INTEGER NOT NULL,
  error      TEXT,
  PRIMARY KEY (media_id, episode)
);

CREATE TABLE airing_seen (
  media_id   INTEGER PRIMARY KEY,
  episode    INTEGER NOT NULL
);
