-- AniList lists shown on Home and the browse pages, so they open fast and work offline.
CREATE TABLE browse_cache (
  key        TEXT PRIMARY KEY,
  items      TEXT NOT NULL,               -- Vec<MediaSummary> as JSON
  fetched_at INTEGER NOT NULL
);
