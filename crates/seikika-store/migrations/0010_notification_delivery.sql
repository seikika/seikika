-- Notifications outside the portal (docs/design/notifications.md §9), and what each person set for
-- their own. A channel is one webhook, or email. Expand/contract only.
CREATE TABLE IF NOT EXISTS seikika.notification_settings (
    portal  TEXT NOT NULL,
    reader  TEXT NOT NULL,                  -- 'user:<id>' in lower case
    muted   TEXT[] NOT NULL DEFAULT '{}',   -- sources, as 'connector:<name>'
    email   BOOLEAN NOT NULL DEFAULT true,
    PRIMARY KEY (portal, reader)
);

-- How far each channel has read the inbox, by revision.
CREATE TABLE IF NOT EXISTS seikika.notification_channels (
    portal   TEXT NOT NULL,
    channel  TEXT NOT NULL,                 -- 'email' | 'webhook:<name>'
    cursor   BIGINT NOT NULL,
    PRIMARY KEY (portal, channel)
);

-- One row per message, person and channel, so no two instances send the same one. It goes with its
-- notification, so what the sender withdrew is not sent.
CREATE TABLE IF NOT EXISTS seikika.notification_deliveries (
    id        TEXT NOT NULL REFERENCES seikika.notifications (id) ON DELETE CASCADE,
    revision  BIGINT NOT NULL,
    channel   TEXT NOT NULL,
    reader    TEXT NOT NULL,
    portal    TEXT NOT NULL,
    state     TEXT NOT NULL DEFAULT 'pending', -- 'pending' | 'sending' | 'sent' | 'skipped' | 'failed' | 'unknown'
    attempts  INTEGER NOT NULL DEFAULT 0,
    due       TIMESTAMPTZ NOT NULL DEFAULT now(), -- when to try next; while 'sending', when the claim ends
    changed   TIMESTAMPTZ NOT NULL DEFAULT now(),
    detail    TEXT,
    PRIMARY KEY (id, revision, channel, reader)
);
CREATE INDEX IF NOT EXISTS notification_deliveries_due
    ON seikika.notification_deliveries (portal, channel, due) WHERE state IN ('pending', 'sending');
CREATE INDEX IF NOT EXISTS notification_deliveries_recent
    ON seikika.notification_deliveries (portal, channel, changed DESC);
