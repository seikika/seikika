-- The active tuple set and its revision change together in PgStore::publish.
CREATE TABLE IF NOT EXISTS seikika.publication_head (
    singleton BOOLEAN PRIMARY KEY CHECK (singleton),
    snapshot_id TEXT NOT NULL REFERENCES seikika.snapshots(snapshot_id),
    generation BIGINT NOT NULL DEFAULT 1,
    policy_since BIGINT NOT NULL DEFAULT 1
);

-- Every replica reads the same tuple view. Its OpenFGA store belongs to one portal.
CREATE TABLE IF NOT EXISTS seikika.authorization_store (
    singleton BOOLEAN PRIMARY KEY CHECK (singleton),
    portal TEXT NOT NULL,
    store_id TEXT NOT NULL
);
