-- Each policy that this database has served. A policy that is not here is new and may take over by
-- itself. One that is here was replaced on purpose, so its return needs an approval.
CREATE TABLE IF NOT EXISTS seikika.served_policies (
    digest TEXT PRIMARY KEY,
    first_seen TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Releases without this table record a policy with each snapshot only.
INSERT INTO seikika.served_policies (digest)
SELECT DISTINCT manifest_hash FROM seikika.snapshots ON CONFLICT DO NOTHING;
