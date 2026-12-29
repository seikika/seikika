-- What each entity scored, by day (docs/design/dashboards.md §5). A row is written on the first day
-- of a new result and holds until the next row, so a result that stays costs nothing. A day has one
-- row at most, with that day's last result. `owner` is who owned the entity then.
-- Expand/contract only.
CREATE TABLE IF NOT EXISTS seikika.score_history (
    portal     TEXT NOT NULL,
    scorecard  TEXT NOT NULL,
    entity     TEXT NOT NULL,
    day        DATE NOT NULL,           -- UTC
    level      TEXT NOT NULL,
    owner      TEXT NOT NULL DEFAULT '',
    outcomes   JSONB NOT NULL,          -- rule → outcome
    PRIMARY KEY (portal, scorecard, entity, day)
);
CREATE INDEX IF NOT EXISTS score_history_by_entity ON seikika.score_history (portal, entity, day);
