ALTER TABLE downloads ADD COLUMN kind TEXT NOT NULL DEFAULT 'chapter';
ALTER TABLE downloads ADD COLUMN format TEXT NOT NULL DEFAULT 'cbz';
ALTER TABLE downloads ADD COLUMN series TEXT;
ALTER TABLE downloads ADD COLUMN volume TEXT;
ALTER TABLE downloads ADD COLUMN items TEXT;
ALTER TABLE downloads ADD COLUMN options TEXT;
ALTER TABLE downloads ADD COLUMN items_done INTEGER NOT NULL DEFAULT 0;
ALTER TABLE downloads ADD COLUMN current REAL;

CREATE INDEX downloads_state ON downloads(state, created_at);
