-- Input versions are a log that Seikika shortens as it grows. A record keeps the version it came
-- with after that version's row is gone, so nothing may require the row. An earlier release runs
-- without the constraints too. Dropping one locks both tables, so look before doing it.
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'raw_records_version_fkey'
             AND conrelid = 'seikika.raw_records'::regclass) THEN
    ALTER TABLE seikika.raw_records DROP CONSTRAINT raw_records_version_fkey;
  END IF;
  IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'native_values_version_fkey'
             AND conrelid = 'seikika.native_values'::regclass) THEN
    ALTER TABLE seikika.native_values DROP CONSTRAINT native_values_version_fkey;
  END IF;
END $$;
