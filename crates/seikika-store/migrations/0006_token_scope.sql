-- A token may be narrowed to one scope (`report:read`); NULL is everything its subject may do.
-- Every start runs this. Changing a table waits for all who read it, such as a backup, so look first.
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid = 'seikika.tokens'::regclass
                 AND attname = 'scope' AND NOT attisdropped) THEN
    ALTER TABLE seikika.tokens ADD COLUMN scope TEXT;
  END IF;
END $$;
