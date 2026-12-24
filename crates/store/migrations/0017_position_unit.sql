-- The episode or chapter the saved place is in. It used to be unknown, so a page could be used
-- for the wrong chapter. Episodes were only saved for the next one to watch. For chapters, the
-- history has the last one that was open.
ALTER TABLE library ADD COLUMN position_unit REAL;
UPDATE library SET position_unit = CASE
    WHEN (SELECT kind FROM media WHERE id = library.media_id) = 'anime' THEN progress + 1
    ELSE (SELECT h.unit FROM history h WHERE h.media_id = library.media_id AND h.unit > library.progress)
  END
WHERE position_s IS NOT NULL;
