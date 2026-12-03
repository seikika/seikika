-- The store's epoch: chosen once, at random, when the schema is created. A restore from a backup
-- of this schema keeps it, so a reader sees the lower version as a rollback; a schema created
-- anew (another cluster, a dropped database) draws a new one, so its versions start over.
CREATE TABLE IF NOT EXISTS seikika.store_epoch (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    epoch TEXT NOT NULL DEFAULT gen_random_uuid()::text
);
INSERT INTO seikika.store_epoch DEFAULT VALUES ON CONFLICT DO NOTHING;
