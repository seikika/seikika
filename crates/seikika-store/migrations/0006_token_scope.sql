-- A token may be narrowed to one scope (`report:read`); NULL is everything its subject may do.
ALTER TABLE seikika.tokens ADD COLUMN IF NOT EXISTS scope TEXT;
