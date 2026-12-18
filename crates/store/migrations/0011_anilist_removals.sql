-- Titles removed here whose AniList entry still has to be deleted.
-- user_id is 0 when the account wasn't known yet.
CREATE TABLE pending_deletes (
  media_id   INTEGER PRIMARY KEY,
  user_id    INTEGER NOT NULL
);

-- The AniList account this row was last seen on. Only such rows are removed
-- when the title disappears from that account's list.
ALTER TABLE library ADD COLUMN anilist_user INTEGER;

-- Adding a title again cancels its removal.
CREATE TRIGGER library_readded AFTER INSERT ON library
BEGIN
  DELETE FROM pending_deletes WHERE media_id = NEW.media_id;
END;
