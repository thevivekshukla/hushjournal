CREATE TABLE IF NOT EXISTS tags (
    id UUID PRIMARY KEY,
    journal_id UUID NOT NULL REFERENCES journals (id) ON DELETE CASCADE,
    label BYTEA NOT NULL,
    label_hash BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ
);

ALTER TABLE tags
    DROP CONSTRAINT IF EXISTS tags_label_len_check,
    DROP CONSTRAINT IF EXISTS tags_label_hash_len_check;
ALTER TABLE tags
    ADD CONSTRAINT tags_label_len_check CHECK (octet_length(label) <= 256),
    ADD CONSTRAINT tags_label_hash_len_check CHECK (octet_length(label_hash) = 32);

CREATE UNIQUE INDEX IF NOT EXISTS tags_journal_label_hash_key ON tags (journal_id, label_hash);

SELECT attach_updated_at_trigger('tags');

CREATE TABLE IF NOT EXISTS entry_tags (
    entry_id UUID NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    tag_id UUID NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (entry_id, tag_id)
);

CREATE INDEX IF NOT EXISTS entry_tags_tag_id_idx ON entry_tags (tag_id);
