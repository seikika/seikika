-- Who did what, and what came of it (docs/design/audit-log.md). `doc` is the event as it is given
-- out; the columns beside it are those a reader selects by. `seq` is assigned under a lock that is
-- held until the commit, so a reader that asks for what came after the last one it has misses none.
-- Expand/contract only.
CREATE TABLE IF NOT EXISTS seikika.audit (
    seq     BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id      TEXT NOT NULL UNIQUE,      -- the same event stored again is one row
    at      TIMESTAMPTZ NOT NULL,
    event   TEXT NOT NULL,
    outcome TEXT NOT NULL,
    actor   TEXT,                      -- the catalog user, or who a refused caller said they were
    target  TEXT,
    doc     JSONB NOT NULL
);
CREATE INDEX IF NOT EXISTS audit_at ON seikika.audit (at);
CREATE INDEX IF NOT EXISTS audit_actor ON seikika.audit (actor, seq);
CREATE INDEX IF NOT EXISTS audit_target ON seikika.audit (target, seq);
