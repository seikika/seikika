-- The person a token was issued to, as the catalog knew them: their user id and their external ids.
-- The subject is only a name, which can go to somebody else. NULL while no catalog user has it.
ALTER TABLE seikika.tokens ADD COLUMN IF NOT EXISTS holder_user TEXT;
ALTER TABLE seikika.tokens ADD COLUMN IF NOT EXISTS holder_ids TEXT[];
