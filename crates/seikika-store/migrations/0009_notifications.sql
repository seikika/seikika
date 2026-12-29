-- The portal's inbox (docs/design/notifications.md §8). `id` is a digest of the portal, the sender
-- and the sender's own key, so a repeated or concurrent send is one row. A row is addressed to
-- people and groups and never copied per person: who may see it is decided when it is read.
-- Expand/contract only.
CREATE SEQUENCE IF NOT EXISTS seikika.notification_revisions;

CREATE TABLE IF NOT EXISTS seikika.notifications (
    id          TEXT PRIMARY KEY,
    portal      TEXT NOT NULL,
    source      TEXT NOT NULL,              -- 'portal' | 'connector:<name>'
    revision    BIGINT NOT NULL,            -- advances only when `message` changes
    recipients  TEXT[] NOT NULL,            -- 'user:<id>' in lower case | 'group:<id>' | 'owner' | 'everyone'
    excluded    TEXT[] NOT NULL DEFAULT '{}',
    entity      TEXT NOT NULL,
    message     JSONB NOT NULL,
    kept        BOOLEAN NOT NULL DEFAULT false, -- stays until its sender withdraws it
    at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS notifications_newest ON seikika.notifications (portal, revision DESC);
CREATE INDEX IF NOT EXISTS notifications_by_source ON seikika.notifications (portal, source, revision DESC);

-- A notification is read once this revision reaches its own.
CREATE TABLE IF NOT EXISTS seikika.notification_reads (
    id        TEXT NOT NULL REFERENCES seikika.notifications (id) ON DELETE CASCADE,
    reader    TEXT NOT NULL,
    revision  BIGINT NOT NULL,
    PRIMARY KEY (id, reader)
);
