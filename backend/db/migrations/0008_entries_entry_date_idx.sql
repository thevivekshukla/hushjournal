CREATE INDEX IF NOT EXISTS entries_notebook_entry_date_id_idx
    ON entries (notebook_id, entry_date, id);
