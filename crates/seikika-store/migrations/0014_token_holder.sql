-- The person a token was issued to, as the catalog knew them: their user id and their external ids.
-- The subject is only a name, which can go to somebody else. NULL while no catalog user has it.
-- Adding a column locks the table even when it is there, so look before doing it.
DO $$ BEGIN
  IF (SELECT count(*) FROM pg_attribute WHERE attrelid = 'seikika.tokens'::regclass
      AND attname IN ('holder_user', 'holder_ids') AND NOT attisdropped) < 2 THEN
    ALTER TABLE seikika.tokens ADD COLUMN IF NOT EXISTS holder_user TEXT,
      ADD COLUMN IF NOT EXISTS holder_ids TEXT[];
  END IF;
END $$;
