-- Browser sessions (docs/design/browser-sign-in.md): only the hash of each cookie is stored.
CREATE TABLE IF NOT EXISTS seikika.sessions (
    session_hash TEXT PRIMARY KEY,
    subject      TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_expires_at ON seikika.sessions (expires_at);
