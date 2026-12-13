ALTER TABLE entries ADD COLUMN IF NOT EXISTS bookmarked BOOLEAN NOT NULL DEFAULT false;

CREATE INDEX IF NOT EXISTS entries_notebook_bookmarked_idx
    ON entries (notebook_id, id) WHERE bookmarked;
