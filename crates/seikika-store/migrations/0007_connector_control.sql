-- Connector control shared by the instances of a portal (docs/design/connector-control.md §9).
-- One instance leads under a lease; the others read its state and pass it calls. Expand/contract
-- only.
CREATE TABLE IF NOT EXISTS seikika.connector_control (
    portal      TEXT PRIMARY KEY,
    holder      TEXT,                       -- the leading instance, or null after a clean release
    term        BIGINT NOT NULL DEFAULT 0,  -- raised by each new leader; fences the one before
    expires_at  TIMESTAMPTZ,
    rev         BIGINT NOT NULL DEFAULT 0,  -- raised by each change to the two tables below
    seq         BIGINT NOT NULL DEFAULT 0,  -- the last command number assigned
    format      INTEGER NOT NULL DEFAULT 1  -- newest state format written
);

CREATE TABLE IF NOT EXISTS seikika.connector_state (
    portal       TEXT NOT NULL,
    connector    TEXT NOT NULL,
    state        JSONB NOT NULL,
    confinement  TEXT,
    rev          BIGINT NOT NULL,
    PRIMARY KEY (portal, connector)
);

CREATE TABLE IF NOT EXISTS seikika.connector_commands (
    portal  TEXT NOT NULL,
    id      TEXT NOT NULL,
    state   JSONB NOT NULL,
    rev     BIGINT NOT NULL,
    PRIMARY KEY (portal, id)
);
CREATE INDEX IF NOT EXISTS connector_commands_rev ON seikika.connector_commands (portal, rev);

-- A request another instance hands to the leader. The leader writes the reply in the transaction
-- that stores the request's effect.
CREATE TABLE IF NOT EXISTS seikika.connector_calls (
    id          TEXT PRIMARY KEY,
    portal      TEXT NOT NULL,
    request     JSONB NOT NULL,
    reply       JSONB,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS connector_calls_open
    ON seikika.connector_calls (portal, created_at) WHERE reply IS NULL;
