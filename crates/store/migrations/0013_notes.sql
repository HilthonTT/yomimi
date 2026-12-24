-- What the person wrote about a title. Kept when the title leaves the library.
CREATE TABLE notes (
  media_id   INTEGER PRIMARY KEY,         -- AniList ID
  text       TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
