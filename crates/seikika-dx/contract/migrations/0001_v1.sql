-- seikika-dx migration 1: v1 publications, scorecards, levels, rule outcomes and views.
-- Applied by `seikika contract migrate ../schema-contract.yaml`. Never edit it once shipped: its
-- SHA-256 is in the ledger of every database that applied it. Add a migration instead.
--
-- A publication is keyed by its publisher, the portal identity that `seikika report` claimed
-- (`publication.publisher.id`, such as github:github.com/812345601), the portal's name and a
-- generation. No credential is stored: the identity provider verified its token, if it had one,
-- and dropped it.

CREATE TABLE custom.seikika_publication (
  publisher     TEXT        NOT NULL
                CHECK (publisher ~ '^[a-z][a-z0-9-]{0,39}:[a-z0-9.:-]+/[A-Za-z0-9._-]+$'),
  portal        TEXT        NOT NULL CHECK (portal ~ '^[a-z0-9][a-z0-9._-]{0,62}$'),
  generation    BIGINT      NOT NULL CHECK (generation > 0),
  attempt       INTEGER     NOT NULL CHECK (attempt > 0),
  published_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  sequence      BIGINT      GENERATED ALWAYS AS IDENTITY UNIQUE,
  via           TEXT        NOT NULL CHECK (via ~ '^[a-z][a-z0-9-]{0,62}$'),
  repository    TEXT,
  ref           TEXT,
  workflow      TEXT,
  event         TEXT,
  run_number    BIGINT      CHECK (run_number > 0),
  commit_sha    TEXT,
  report_sha256 TEXT        NOT NULL CHECK (report_sha256 ~ '^[0-9a-f]{64}$'),
  report        BYTEA       NOT NULL CHECK (octet_length(report) BETWEEN 2 AND 16777216),
  PRIMARY KEY (publisher, portal, generation)
);
CREATE INDEX seikika_publication_newest
  ON custom.seikika_publication (publisher, portal, sequence DESC);

CREATE TABLE custom.seikika_scorecard (
  publisher   TEXT    NOT NULL,
  portal      TEXT    NOT NULL,
  generation  BIGINT  NOT NULL,
  scorecard   TEXT    NOT NULL,
  title       TEXT,
  levels      TEXT    NOT NULL,
  level_count INTEGER NOT NULL CHECK (level_count >= 0),
  PRIMARY KEY (publisher, portal, generation, scorecard),
  FOREIGN KEY (publisher, portal, generation)
    REFERENCES custom.seikika_publication ON DELETE CASCADE
);

CREATE TABLE custom.seikika_level (
  publisher   TEXT    NOT NULL,
  portal      TEXT    NOT NULL,
  generation  BIGINT  NOT NULL,
  scorecard   TEXT    NOT NULL,
  entity      TEXT    NOT NULL,
  entity_kind TEXT    NOT NULL,
  entity_key  TEXT    NOT NULL,
  level       TEXT    NOT NULL,
  level_rank  INTEGER NOT NULL CHECK (level_rank >= 0),
  PRIMARY KEY (publisher, portal, generation, scorecard, entity),
  FOREIGN KEY (publisher, portal, generation, scorecard)
    REFERENCES custom.seikika_scorecard ON DELETE CASCADE
);
CREATE INDEX seikika_level_entity_key ON custom.seikika_level (entity_key, scorecard);

CREATE TABLE custom.seikika_rule_outcome (
  publisher  TEXT   NOT NULL,
  portal     TEXT   NOT NULL,
  generation BIGINT NOT NULL,
  scorecard  TEXT   NOT NULL,
  entity     TEXT   NOT NULL,
  rule       TEXT   NOT NULL,
  outcome    TEXT   NOT NULL,
  evidence   TEXT,
  PRIMARY KEY (publisher, portal, generation, scorecard, entity, rule),
  FOREIGN KEY (publisher, portal, generation, scorecard, entity)
    REFERENCES custom.seikika_level ON DELETE CASCADE
);

-- The read surface. `current` marks each publisher's newest publication of each portal, in the
-- order the database wrote them.
CREATE VIEW custom.seikika_v1_publications AS
SELECT p.publisher, p.portal, p.generation, p.attempt, p.published_at, p.via, p.repository,
       p.ref, p.workflow, p.event, p.run_number, p.commit_sha, p.report_sha256, p.sequence,
       row_number() OVER (PARTITION BY p.publisher, p.portal
                          ORDER BY p.sequence DESC) = 1 AS current
FROM custom.seikika_publication p;

CREATE VIEW custom.seikika_v1_levels AS
SELECT p.publisher, p.portal, p.generation, p.published_at, p.repository, p.current,
       l.scorecard, l.entity, l.entity_kind, l.entity_key, l.level, l.level_rank, s.level_count
FROM custom.seikika_v1_publications p
JOIN custom.seikika_scorecard s
  ON s.publisher = p.publisher AND s.portal = p.portal AND s.generation = p.generation
JOIN custom.seikika_level l
  ON l.publisher = s.publisher AND l.portal = s.portal AND l.generation = s.generation
 AND l.scorecard = s.scorecard;

CREATE VIEW custom.seikika_v1_rule_outcomes AS
SELECT l.publisher, l.portal, l.generation, l.published_at, l.repository, l.current,
       l.scorecard, l.entity, l.entity_key, o.rule, o.outcome, o.evidence
FROM custom.seikika_v1_levels l
JOIN custom.seikika_rule_outcome o
  ON o.publisher = l.publisher AND o.portal = l.portal AND o.generation = l.generation
 AND o.scorecard = l.scorecard AND o.entity = l.entity;
