#!/usr/bin/env python3
"""Carry Seikika report publications through DX custom tables, signed by GitHub.

A fitting between two tools, not part of Seikika: Seikika knows nothing of DX, and DX knows
nothing of Seikika. DX custom tables are ordinary Postgres tables in the `custom` schema of a
DX Data Cloud database (https://docs.getdx.com/custom-tables/), which every team's workflow
shares. A shared database is an integration channel with no owner, so this script treats the
tables as a versioned contract and every row as a claim to be checked:

* Identity. A publication belongs to the GitHub repository that wrote it. In GitHub Actions the
  script asks GitHub for an OIDC token whose audience commits to the portal name and the
  report's SHA-256, verifies it, and keys the rows by the token's `repository_id`. A team's
  workflow can only write under its own repository; the token is stored with the report, so
  any reader can check GitHub's signature later without trusting the database.
* Contract. Tables are created by numbered migrations recorded, with checksums, in
  custom.seikika_dx_migrations. Each records the oldest writer and reader it still supports, so
  teams that pin different versions of this script can share one database, and one that is too
  old refuses instead of writing rows a newer reader misreads. Queries read the
  custom.seikika_v1_* views, whose columns never change within v1.

    seikika_dx.py publish REPORT [--portal NAME] [--keep N] [policy]
        Store REPORT (a `seikika report -o web` report.json), signed by GitHub, with its
        scorecard levels and rule outcomes as rows that DX can query. Needs
        `permissions: id-token: write`; --unsigned --generation N stores it unsigned instead.
    seikika_dx.py read --portal NAME --repository OWNER/NAME [--repository-id N] [--max-age D] [policy]
        Print the newest verified publication, byte for byte. A Seikika parent runs this as a
        `federation.reportSources` command. --unsigned reads unsigned publications instead.
    seikika_dx.py audit [--max-age D] [policy]
        Verify every current publication and that its rows match its report.
    seikika_dx.py check | migrate
        Check the database against this script's contract, or apply its migrations.

Policy (the same defaults on both sides): --ref refs/heads/main, --event push, --event
workflow_dispatch, --event schedule, and optionally --workflow .github/workflows/seikika.yml.

The connection string comes from DX_DATACLOUD_URL (a DX DB user's URL: read_write to publish,
read is enough otherwise). It reaches psql through libpq's PG* variables, never a command line.
Exit status: 0 on success (and when a newer run has already published), 1 when a publication is
missing, unverifiable, stale or tampered with, 2 on a usage, connection or contract error.
"""

import argparse
import base64
import datetime
import hashlib
import hmac
import ipaddress
import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import urllib.error
import urllib.parse
import urllib.request

ENV_URL = "DX_DATACLOUD_URL"
GITHUB_ISSUER = "https://token.actions.githubusercontent.com"
MAX_REPORT = 16 * 1024 * 1024  # the most a Seikika parent accepts from one child
LEEWAY = 60  # seconds of clock skew tolerated around a token's nbf, iat and exp
NAME = re.compile(r"[a-z0-9][a-z0-9._-]{0,62}")
REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+")
DURATION = re.compile(r"(\d+)([smhd])")
B64URL = re.compile(r"[A-Za-z0-9_-]*")
# DER prefix of a SHA-256 DigestInfo (RFC 8017 §9.2, note 1).
SHA256_DIGEST_INFO = bytes.fromhex("3031300d060960864801650304020105000420")


class Refused(Exception):
    """A publication is missing, unverifiable, stale or tampered with (exit 1)."""


class Failed(Exception):
    """A usage, connection or contract error (exit 2)."""


# --- The contract -------------------------------------------------------------------------------
#
# Migrations are append-only. Never edit one that has shipped: its checksum is in every database
# that applied it, and a changed migration makes this script refuse to run there (as Flyway's
# validate does). An additive change (a nullable column, a new table, a column appended to a
# view) keeps min_writer and min_reader. A change older writers would get wrong raises
# min_writer; one older readers would misread raises min_reader; a change to the meaning of a
# v1 view's column goes in new v2 views instead, next to v1, until every query has moved.


def migration(number, description, min_writer, min_reader, sql):
    return {"id": number, "description": description, "min_writer": min_writer,
            "min_reader": min_reader, "sql": textwrap.dedent(sql).strip()}


MIGRATIONS = [
    migration(1, "v1 publications, scorecards, levels, rule outcomes and views", 1, 1, """
        CREATE TABLE custom.seikika_publication (
          publisher     TEXT        NOT NULL CHECK (publisher ~ '^(github:[0-9]+|unsigned)$'),
          portal        TEXT        NOT NULL CHECK (portal ~ '^[a-z0-9][a-z0-9._-]{0,62}$'),
          generation    BIGINT      NOT NULL CHECK (generation > 0),
          attempt       INTEGER     NOT NULL CHECK (attempt > 0),
          attested_at   TIMESTAMPTZ NOT NULL,
          published_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
          sequence      BIGINT      GENERATED ALWAYS AS IDENTITY UNIQUE,
          writer        INTEGER     NOT NULL CHECK (writer > 0),
          issuer        TEXT,
          repository    TEXT,
          repository_id BIGINT,
          owner_id      BIGINT,
          workflow      TEXT,
          run_number    BIGINT,
          ref           TEXT,
          event         TEXT,
          commit_sha    TEXT,
          run_url       TEXT,
          token         TEXT,
          statement     TEXT        NOT NULL,
          report_sha256 TEXT        NOT NULL CHECK (report_sha256 ~ '^[0-9a-f]{64}$'),
          report        BYTEA       NOT NULL CHECK (octet_length(report) BETWEEN 2 AND 16777216),
          PRIMARY KEY (publisher, portal, generation),
          CHECK ((publisher = 'unsigned') = (token IS NULL)),
          CHECK (publisher = 'unsigned' OR (publisher = 'github:' || repository_id
                 AND repository IS NOT NULL AND workflow IS NOT NULL
                 AND run_number IS NOT NULL AND issuer IS NOT NULL))
        );
        CREATE INDEX seikika_publication_newest
          ON custom.seikika_publication (publisher, portal, sequence DESC);
        CREATE INDEX seikika_publication_repository
          ON custom.seikika_publication (repository, portal);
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
        CREATE VIEW custom.seikika_v1_publications AS
        SELECT p.publisher, p.portal, p.generation, p.attempt, p.attested_at, p.published_at,
               p.repository, p.repository_id, p.workflow, p.run_number, p.ref, p.commit_sha,
               p.run_url, p.token IS NOT NULL AS signed, p.report_sha256, p.sequence,
               row_number() OVER (PARTITION BY p.publisher, p.portal
                                  ORDER BY p.sequence DESC) = 1 AS current
        FROM custom.seikika_publication p;
        CREATE VIEW custom.seikika_v1_levels AS
        SELECT p.publisher, p.portal, p.generation, p.attested_at, p.repository, p.signed,
               p.current, l.scorecard, l.entity, l.entity_kind, l.entity_key, l.level,
               l.level_rank, s.level_count
        FROM custom.seikika_v1_publications p
        JOIN custom.seikika_scorecard s
          ON s.publisher = p.publisher AND s.portal = p.portal AND s.generation = p.generation
        JOIN custom.seikika_level l
          ON l.publisher = s.publisher AND l.portal = s.portal AND l.generation = s.generation
         AND l.scorecard = s.scorecard;
        CREATE VIEW custom.seikika_v1_rule_outcomes AS
        SELECT l.publisher, l.portal, l.generation, l.attested_at, l.repository, l.signed,
               l.current, l.scorecard, l.entity, l.entity_key, o.rule, o.outcome, o.evidence
        FROM custom.seikika_v1_levels l
        JOIN custom.seikika_rule_outcome o
          ON o.publisher = l.publisher AND o.portal = l.portal AND o.generation = l.generation
         AND o.scorecard = l.scorecard AND o.entity = l.entity;
    """),
]
CONTRACT = MIGRATIONS[-1]["id"]  # the newest migration this script knows

# What `check` compares the database with: each relation's columns, in order, with their types.
COLUMNS = {
    "seikika_publication": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("attempt", "integer"), ("attested_at", "timestamp with time zone"),
        ("published_at", "timestamp with time zone"), ("sequence", "bigint"),
        ("writer", "integer"),
        ("issuer", "text"), ("repository", "text"), ("repository_id", "bigint"),
        ("owner_id", "bigint"), ("workflow", "text"), ("run_number", "bigint"), ("ref", "text"),
        ("event", "text"), ("commit_sha", "text"), ("run_url", "text"), ("token", "text"),
        ("statement", "text"), ("report_sha256", "text"), ("report", "bytea")],
    "seikika_scorecard": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("scorecard", "text"), ("title", "text"), ("levels", "text"), ("level_count", "integer")],
    "seikika_level": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("scorecard", "text"), ("entity", "text"), ("entity_kind", "text"),
        ("entity_key", "text"), ("level", "text"), ("level_rank", "integer")],
    "seikika_rule_outcome": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("scorecard", "text"), ("entity", "text"), ("rule", "text"), ("outcome", "text"),
        ("evidence", "text")],
    "seikika_v1_publications": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("attempt", "integer"), ("attested_at", "timestamp with time zone"),
        ("published_at", "timestamp with time zone"), ("repository", "text"),
        ("repository_id", "bigint"), ("workflow", "text"), ("run_number", "bigint"),
        ("ref", "text"), ("commit_sha", "text"), ("run_url", "text"), ("signed", "boolean"),
        ("report_sha256", "text"), ("sequence", "bigint"), ("current", "boolean")],
    "seikika_v1_levels": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("attested_at", "timestamp with time zone"), ("repository", "text"),
        ("signed", "boolean"), ("current", "boolean"), ("scorecard", "text"),
        ("entity", "text"), ("entity_kind", "text"), ("entity_key", "text"), ("level", "text"),
        ("level_rank", "integer"), ("level_count", "integer")],
    "seikika_v1_rule_outcomes": [
        ("publisher", "text"), ("portal", "text"), ("generation", "bigint"),
        ("attested_at", "timestamp with time zone"), ("repository", "text"),
        ("signed", "boolean"), ("current", "boolean"), ("scorecard", "text"),
        ("entity", "text"), ("entity_key", "text"), ("rule", "text"), ("outcome", "text"),
        ("evidence", "text")],
}
COPY_COLUMNS = {
    "seikika_publication": (
        "publisher", "portal", "generation", "attempt", "attested_at", "writer", "issuer",
        "repository", "repository_id", "owner_id", "workflow", "run_number", "ref", "event",
        "commit_sha", "run_url", "token", "statement", "report_sha256", "report"),
    "seikika_scorecard": (
        "publisher", "portal", "generation", "scorecard", "title", "levels", "level_count"),
    "seikika_level": (
        "publisher", "portal", "generation", "scorecard", "entity", "entity_kind",
        "entity_key", "level", "level_rank"),
    "seikika_rule_outcome": (
        "publisher", "portal", "generation", "scorecard", "entity", "rule", "outcome",
        "evidence"),
}

LEDGER = "custom.seikika_dx_migrations"
# The ledger itself is not a migration: like Flyway's schema history table, its shape is fixed.
LEDGER_SQL = f"""
CREATE TABLE IF NOT EXISTS {LEDGER} (
  id          INTEGER     PRIMARY KEY,
  description TEXT        NOT NULL,
  sha256      TEXT        NOT NULL,
  min_writer  INTEGER     NOT NULL,
  min_reader  INTEGER     NOT NULL,
  applied_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  applied_by  TEXT        NOT NULL
);"""
# Two-key advisory locks, so they cannot collide with another application's single-key locks.
LOCK = "hashtext('seikika_dx')"
PREFIX = "seikika-dx: "


def checksum(m):
    return hashlib.sha256(m["sql"].encode()).hexdigest()


def fail_unless(condition, message):
    """SQL that aborts the transaction with MESSAGE unless CONDITION holds. A cast error carries
    the message without needing PL/pgSQL, which a DX DB user may not be allowed to use. The cast
    wraps the CASE, because the planner folds a constant cast inside it before evaluating."""
    quoted = (PREFIX + message).replace("'", "''").replace('"', "")
    return f"SELECT (CASE WHEN ({condition}) THEN NULL ELSE '{quoted}' END)::integer;"


def ledger_checks(role):
    """SQL asserting that this script may act as ROLE (writer or reader) on the database."""
    limit = "min_writer" if role == "writer" else "min_reader"
    sql = [fail_unless(f"to_regclass('{LEDGER}') IS NOT NULL",
                       "contract: no Seikika tables in the custom schema yet (publish creates them)"),
           fail_unless(f"(SELECT COALESCE(max({limit}), 0) FROM {LEDGER}) <= {CONTRACT}",
                       f"contract: this database needs a newer seikika_dx.py to act as a {role} "
                       f"(this one implements migration {CONTRACT})")]
    for m in MIGRATIONS:
        sql.append(fail_unless(
            f"NOT EXISTS (SELECT 1 FROM {LEDGER} WHERE id = {m['id']} "
            f"AND sha256 <> '{checksum(m)}')",
            f"contract: migration {m['id']} in the database differs from this script's"))
    return sql


def migrate_sql():
    """Apply the migrations this script knows that the database lacks, under an exclusive lock.
    psql's \\if keeps a database that is already current to SELECTs only."""
    sql = ["SET LOCAL lock_timeout = '60s';",
           f"SELECT pg_advisory_xact_lock({LOCK}, hashtext('schema'));",
           f"SELECT to_regclass('{LEDGER}') IS NULL AS no_ledger \\gset",
           "\\if :no_ledger", LEDGER_SQL, "\\endif"]
    for m in MIGRATIONS:
        name = f"apply_{m['id']}"
        sql += [f"SELECT NOT EXISTS (SELECT 1 FROM {LEDGER} WHERE id = {m['id']}) AS {name} \\gset",
                f"\\if :{name}", m["sql"],
                f"INSERT INTO {LEDGER} (id, description, sha256, min_writer, min_reader, applied_by)"
                f" VALUES ({m['id']}, {sql_literal(m['description'])}, '{checksum(m)}', {m['min_writer']},"
                f" {m['min_reader']}, 'seikika_dx.py contract {CONTRACT}');",
                "\\endif"]
    return sql + ledger_checks("writer")


# --- Postgres -----------------------------------------------------------------------------------


def libpq_env():
    """The PG* variables for psql, from the DX connection string in DX_DATACLOUD_URL."""
    url = os.environ.get(ENV_URL, "")
    if not url:
        raise Failed(f"set {ENV_URL} to a DX DB user's connection string")
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("postgres", "postgresql") or not parts.hostname:
        raise Failed(f"{ENV_URL} must be a postgres://user:password@host:port/database URL")
    query = dict(urllib.parse.parse_qsl(parts.query))
    env = {key: value for key, value in os.environ.items()
           if not key.startswith("PG") and key != ENV_URL}
    env.update({
        "PGHOST": parts.hostname,
        "PGPORT": str(parts.port or 5432),
        "PGUSER": urllib.parse.unquote(parts.username or ""),
        "PGPASSWORD": urllib.parse.unquote(parts.password or ""),
        "PGDATABASE": urllib.parse.unquote(parts.path.lstrip("/")) or "postgres",
        # DX serves its database over TLS; a local stand-in can say sslmode=disable.
        "PGSSLMODE": query.get("sslmode", "require"),
        "PGCONNECT_TIMEOUT": query.get("connect_timeout", "15"),
        "PGAPPNAME": f"seikika-dx/{CONTRACT}",
        "PGOPTIONS": "-c statement_timeout=300000 -c idle_in_transaction_session_timeout=300000",
    })
    return env


def psql(lines, variables=None):
    """Run SQL in one transaction and return psql's unaligned, tuples-only output lines."""
    argv = ["psql", "--no-psqlrc", "--quiet", "--no-align", "--tuples-only",
            "--single-transaction", "--set", "ON_ERROR_STOP=1", "--file", "-"]
    for key, value in (variables or {}).items():
        argv += ["--set", f"{key}={value}"]
    env = libpq_env()
    try:
        done = subprocess.run(argv, input="\n".join(lines) + "\n", capture_output=True, text=True,
                              env=env, timeout=600, check=False)
    except FileNotFoundError as e:
        raise Failed("psql is not installed (apt-get install postgresql-client)") from e
    except subprocess.TimeoutExpired as e:
        raise Failed("psql did not finish within 600 s") from e
    if done.returncode != 0:
        error = redact(done.stderr.strip(), env)
        ours = re.search(re.escape(PREFIX) + r'(stale|contract|refused): ([^"]*)', error)
        if ours and ours[1] == "stale":
            raise Stale(ours[2])
        if ours and ours[1] == "refused":
            raise Refused(ours[2])
        if ours:
            raise Failed(ours[2])
        raise Failed(f"psql failed: {error}")
    return [line for line in done.stdout.splitlines() if line.strip()]


class Stale(Exception):
    """A newer run of the same workflow has already published (exit 0)."""


def redact(message, env):
    """psql's error without the database's host, user and password, because a parent may put it
    in a public report as the source's error."""
    for key in ("PGPASSWORD", "PGHOST", "PGUSER"):
        if env.get(key):
            message = message.replace(env[key], f"<{key[2:].lower()}>")
    return message


def copy_text(value):
    """One field in COPY's text format: \\N for NULL, bytes as bytea hex, and backslash and
    control characters escaped."""
    if value is None:
        return r"\N"
    if isinstance(value, bytes):
        return "\\\\x" + value.hex()
    text = str(value)
    return (text.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r")
            .replace("\t", "\\t"))


def sql_literal(value):
    return "'" + str(value).replace("'", "''") + "'"


# --- The report and its rows --------------------------------------------------------------------


def load_report(path):
    with open(path, "rb") as f:
        raw = f.read(MAX_REPORT + 1)
    if len(raw) > MAX_REPORT:
        raise Failed(f"{path} is over {MAX_REPORT} bytes, more than a Seikika parent accepts")
    try:
        report = json.loads(raw)
    except ValueError as e:
        raise Failed(f"{path} is not JSON: {e}") from e
    if not isinstance(report, dict) or not isinstance(report.get("scores"), dict):
        raise Failed(f"{path} is not a Seikika report (no scores)")
    return raw, report


def derived(report):
    """The scorecards, levels and rule outcomes of every scored entity in a report, without the
    publication's key. The writer stores these; `audit` recomputes them to find drift."""
    scorecards, levels, outcomes = [], [], []
    definitions = report.get("scorecards") or {}
    for scorecard, entities in sorted(report["scores"].items()):
        definition = definitions.get(scorecard) or {}
        order = [str(level) for level in definition.get("levels") or []]
        scorecards.append((scorecard, definition.get("title"), json.dumps(order), len(order)))
        for entity, score in sorted((entities or {}).items()):
            kind, _, key = entity.partition(":")
            level = (score or {}).get("level") or "none"
            rank = order.index(level) + 1 if level in order else 0
            levels.append((scorecard, entity, kind, key or entity, level, rank))
            evidence = score.get("evidence") or {}
            for rule, outcome in sorted((score.get("rules") or {}).items()):
                said = evidence.get(rule)
                outcomes.append((scorecard, entity, rule, str(outcome),
                                 json.dumps(said) if said else None))
    return {"seikika_scorecard": scorecards, "seikika_level": levels,
            "seikika_rule_outcome": outcomes}


def statement(portal, sha256):
    """What a publication's token attests: this portal's report has this digest, under contract
    v1. The token's audience is this statement's digest, so GitHub's signature covers it."""
    return f"seikika-dx publication v1\nportal: {portal}\nreport-sha256: {sha256}\n"


def audience(text):
    return "seikika-dx:v1:" + hashlib.sha256(text.encode()).hexdigest()


# --- GitHub OIDC --------------------------------------------------------------------------------


def loopback(url):
    host = urllib.parse.urlsplit(url).hostname or ""
    try:
        return host == "localhost" or ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


def fetch(url, headers=None, limit=1024 * 1024):
    """GET a small JSON document over HTTPS (or HTTP to loopback, for a local stand-in)."""
    if urllib.parse.urlsplit(url).scheme != "https" and not loopback(url):
        raise Failed(f"refusing to fetch {url} over plain HTTP")
    handlers = [urllib.request.ProxyHandler({})] if loopback(url) else []
    opener = urllib.request.build_opener(*handlers)
    request = urllib.request.Request(url, headers={"Accept": "application/json", **(headers or {})})
    try:
        with opener.open(request, timeout=15) as response:
            body = response.read(limit + 1)
    except (urllib.error.URLError, OSError) as e:
        raise Failed(f"could not fetch {urllib.parse.urlsplit(url).netloc}: {e}") from e
    if len(body) > limit:
        raise Failed(f"{urllib.parse.urlsplit(url).netloc} sent more than {limit} bytes")
    try:
        return json.loads(body)
    except ValueError as e:
        raise Failed(f"{urllib.parse.urlsplit(url).netloc} did not send JSON") from e


_JWKS = {}


def jwks(issuer):
    """The issuer's signing keys, found through its OpenID configuration."""
    if issuer not in _JWKS:
        config = fetch(issuer.rstrip("/") + "/.well-known/openid-configuration")
        if config.get("issuer") != issuer:
            raise Failed(f"{issuer} names another issuer in its OpenID configuration")
        uri = config.get("jwks_uri") or ""
        if urllib.parse.urlsplit(uri).hostname != urllib.parse.urlsplit(issuer).hostname:
            raise Failed(f"{issuer}'s jwks_uri is on another host")
        _JWKS[issuer] = fetch(uri).get("keys") or []
    return _JWKS[issuer]


def b64url(text):
    if not isinstance(text, str) or not B64URL.fullmatch(text):
        raise Refused("token: not base64url")
    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


def json_object(data):
    def no_duplicates(pairs):
        keys = [k for k, _ in pairs]
        if len(keys) != len(set(keys)):
            raise Refused("token: a JSON object repeats a member")
        return dict(pairs)

    try:
        value = json.loads(data, object_pairs_hook=no_duplicates)
    except ValueError as e:
        raise Refused("token: not JSON") from e
    if not isinstance(value, dict):
        raise Refused("token: not a JSON object")
    return value


def verify_rs256(signing_input, signature, key):
    """RSASSA-PKCS1-v1_5 with SHA-256 (RFC 8017 §8.2.2): rebuild the encoded message and compare
    it whole, so a malformed padding can never be accepted."""
    if key.get("kty") != "RSA" or key.get("alg", "RS256") != "RS256" or key.get("use", "sig") != "sig":
        raise Refused("token: the signing key is not an RS256 key")
    n = int.from_bytes(b64url(key.get("n", "")), "big")
    e = int.from_bytes(b64url(key.get("e", "")), "big")
    if n.bit_length() < 2048 or e < 3 or e % 2 == 0:
        raise Refused("token: the signing key is too weak")
    k = (n.bit_length() + 7) // 8
    s = int.from_bytes(signature, "big")
    if len(signature) != k or s >= n:
        raise Refused("token: the signature does not verify")
    t = SHA256_DIGEST_INFO + hashlib.sha256(signing_input).digest()
    expected = b"\x00\x01" + b"\xff" * (k - len(t) - 3) + b"\x00" + t
    if not hmac.compare_digest(pow(s, e, n).to_bytes(k, "big"), expected):
        raise Refused("token: the signature does not verify")


def verify_token(token, issuer, expected_audience):
    """Verify a GitHub Actions OIDC token's signature, issuer and audience; return its claims.
    Expiry is the caller's business: a stored token is an attestation long after it expires."""
    parts = token.split(".") if isinstance(token, str) else []
    if len(parts) != 3:
        raise Refused("token: not a JWS compact serialization")
    header = json_object(b64url(parts[0]))
    claims = json_object(b64url(parts[1]))
    if header.get("alg") != "RS256":  # RFC 8725 §3.1: one algorithm, chosen by the verifier
        raise Refused(f"token: algorithm {header.get('alg')!r} is not RS256")
    if header.get("typ", "JWT") != "JWT" or "crit" in header:
        raise Refused("token: unexpected typ or crit header")
    keys = [key for key in jwks(issuer) if key.get("kid") == header.get("kid")]
    if len(keys) != 1:
        raise Refused(f"token: {issuer} has no signing key {header.get('kid')!r} "
                      "(it may have been rotated out; publish again)")
    verify_rs256(f"{parts[0]}.{parts[1]}".encode(), b64url(parts[2]), keys[0])
    if claims.get("iss") != issuer:
        raise Refused("token: another issuer")
    aud = claims.get("aud")
    if aud != expected_audience and not (isinstance(aud, list) and aud == [expected_audience]):
        raise Refused("token: its audience is not this publication")  # RFC 8725 §3.9
    for name in ("iat", "exp"):
        if not isinstance(claims.get(name), int):
            raise Refused(f"token: no numeric {name}")
    return claims


def claim(claims, name, pattern=r".+"):
    value = claims.get(name)
    value = str(value) if isinstance(value, (str, int)) and not isinstance(value, bool) else None
    if value is None or not re.fullmatch(pattern, value):
        raise Refused(f"token: claim {name} is missing or malformed")
    return value


def identity(claims, policy):
    """The publisher a verified token names, checked against the ref, event and workflow
    policy. Every column a reader relies on comes from here, never from an argument."""
    repository = claim(claims, "repository", REPOSITORY.pattern)
    workflow_ref = claim(claims, "workflow_ref")
    path, _, workflow_at = workflow_ref.removeprefix(repository + "/").partition("@")
    if not workflow_ref.startswith(repository + "/") or not path:
        raise Refused("token: workflow_ref is not in the token's repository")
    ref = claim(claims, "ref")
    event = claim(claims, "event_name")
    if ref not in policy.ref:
        raise Refused(f"token: ref {ref} is not one of {', '.join(policy.ref)}")
    if event not in policy.event:
        raise Refused(f"token: event {event} is not one of {', '.join(policy.event)}")
    if policy.workflow and (path != policy.workflow or workflow_at != ref):
        raise Refused(f"token: workflow {path}@{workflow_at} is not {policy.workflow}@{ref}")
    repository_id = int(claim(claims, "repository_id", r"[1-9][0-9]{0,18}"))
    return {
        "publisher": f"github:{repository_id}",
        "repository": repository,
        "repository_id": repository_id,
        "owner_id": int(claim(claims, "repository_owner_id", r"[1-9][0-9]{0,18}")),
        "generation": int(claim(claims, "run_id", r"[1-9][0-9]{0,18}")),
        "attempt": int(claim(claims, "run_attempt", r"[1-9][0-9]{0,8}")),
        "run_number": int(claim(claims, "run_number", r"[1-9][0-9]{0,18}")),
        "workflow": path,
        "ref": ref,
        "event": event,
        "commit_sha": claims.get("sha") or claims.get("workflow_sha"),
        "attested_at": claims["iat"],
    }


def request_token(aud):
    """Ask GitHub Actions for an OIDC token with this audience, as actions/core getIDToken does."""
    url = os.environ.get("ACTIONS_ID_TOKEN_REQUEST_URL")
    bearer = os.environ.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN")
    if not url or not bearer:
        raise Failed("no GitHub OIDC token: give the job `permissions: id-token: write`, "
                     "or pass --unsigned --generation N outside GitHub Actions")
    url += ("&" if "?" in url else "?") + "audience=" + urllib.parse.quote(aud, safe="")
    token = fetch(url, {"Authorization": f"bearer {bearer}"}).get("value")
    if not isinstance(token, str):
        raise Failed("GitHub sent no OIDC token")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::add-mask::{token}", flush=True)  # it is a bearer credential until it expires
    return token


# --- Commands -----------------------------------------------------------------------------------


def stamp(epoch):
    return datetime.datetime.fromtimestamp(epoch, datetime.timezone.utc).isoformat()


def publish(args):
    raw, report = load_report(args.report)
    said = (report.get("publication") or {}).get("portal")
    portal = args.portal or said
    if not portal or not NAME.fullmatch(portal):
        raise Failed("give --portal NAME (the report names no valid portal)")
    if said and said != portal:
        raise Failed(f"the report is portal {said!r}, not {portal!r}")
    digest = hashlib.sha256(raw).hexdigest()
    text = statement(portal, digest)
    if args.unsigned:
        if not args.generation:
            raise Failed("--unsigned needs --generation N")
        who = {"publisher": "unsigned", "generation": args.generation, "attempt": 1,
               "attested_at": datetime.datetime.now(datetime.timezone.utc).timestamp(),
               "repository": None, "repository_id": None, "owner_id": None, "workflow": None,
               "run_number": None, "ref": None, "event": None, "commit_sha": None}
        token = issuer = run_url = None
    else:
        if args.generation:
            raise Failed("--generation is only for --unsigned: a signed publication's "
                         "generation is its GitHub Actions run")
        issuer = args.issuer
        token = request_token(audience(text))
        claims = verify_token(token, issuer, audience(text))
        now = datetime.datetime.now(datetime.timezone.utc).timestamp()
        if not claims.get("nbf", claims["iat"]) - LEEWAY <= now <= claims["exp"] + LEEWAY:
            raise Failed("GitHub's token is not valid now; check the runner's clock")
        who = identity(claims, args)
        server = os.environ.get("GITHUB_SERVER_URL", "https://github.com")
        run_url = (f"{server}/{who['repository']}/actions/runs/{who['generation']}"
                   f"/attempts/{who['attempt']}")
    key = {"publisher": who["publisher"], "portal": portal, "generation": who["generation"]}
    rows = {"seikika_publication": [(
        who["publisher"], portal, who["generation"], who["attempt"], stamp(who["attested_at"]),
        CONTRACT, issuer, who["repository"], who["repository_id"], who["owner_id"],
        who["workflow"], who["run_number"], who["ref"], who["event"], who["commit_sha"],
        run_url, token, text, digest, raw)]}
    for table, records in derived(report).items():
        rows[table] = [(key["publisher"], portal, key["generation"], *r) for r in records]
    where = "publisher = :'publisher' AND portal = :'portal'"
    with tempfile.TemporaryDirectory(prefix="seikika-dx-") as tmp:
        psql(migrate_sql())  # its own transaction: a migration takes an exclusive lock
        script = ["SET LOCAL lock_timeout = '60s';",
                  f"SELECT pg_advisory_xact_lock_shared({LOCK}, hashtext('schema'));",
                  *ledger_checks("writer"),
                  f"SELECT pg_advisory_xact_lock({LOCK}, hashtext(:'publisher' || '/' || :'portal'));"]
        if who["workflow"]:
            # A run that finishes after a newer run of the same workflow has published is stale.
            script.append(fail_unless(
                f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
                " AND workflow = :'workflow' AND run_number > :run_number)",
                "stale: a newer run of this workflow has already published"))
        script += [
            fail_unless(f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
                        " AND generation = :generation AND attempt > :attempt)",
                        "stale: a later attempt of this run has already published"),
            fail_unless(f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
                        " AND generation = :generation AND attempt = :attempt"
                        " AND report_sha256 <> :'sha256')",
                        "refused: this attempt already published a different report"),
            f"SELECT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
            " AND generation = :generation AND attempt = :attempt) AS already \\gset",
            "\\if :already", "\\echo already published", "\\else",
            # A re-run replaces the earlier attempt; the foreign keys remove its rows.
            f"DELETE FROM custom.seikika_publication WHERE {where} AND generation = :generation;"]
        for table, records in rows.items():
            path = os.path.join(tmp, f"{table}.tsv")
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                for record in records:
                    f.write("\t".join(copy_text(v) for v in record) + "\n")
            script.append(f"\\copy custom.{table} ({', '.join(COPY_COLUMNS[table])}) "
                          f"FROM {sql_literal(path)}")
        script.append("\\endif")
        if args.keep:
            script.append(
                f"DELETE FROM custom.seikika_publication WHERE {where} AND generation NOT IN ("
                f"SELECT generation FROM custom.seikika_publication WHERE {where}"
                " ORDER BY sequence DESC LIMIT :keep);")
        variables = {**key, "attempt": who["attempt"], "sha256": digest, "keep": args.keep,
                     "workflow": who["workflow"] or "", "run_number": who["run_number"] or 0}
        try:
            done = psql(script, variables)
        except Stale as e:
            print(f"seikika-dx: not published: {e}", file=sys.stderr)
            return
    if "already published" in done:
        print(f"{portal} generation {who['generation']} attempt {who['attempt']} was already "
              "published with this report", file=sys.stderr)
        return
    print(f"published {portal} as {who['repository'] or 'unsigned'} generation "
          f"{who['generation']} attempt {who['attempt']}: "
          f"{len(rows['seikika_level'])} levels, {len(rows['seikika_rule_outcome'])} rule outcomes",
          file=sys.stderr)


def namespace(args):
    """SQL selecting the publications a reader asked for, and its psql variables."""
    if args.unsigned:
        return "publisher = 'unsigned'", {}
    if args.repository_id:
        return "publisher = :'publisher'", {"publisher": f"github:{args.repository_id}"}
    return "repository = :'repository' AND token IS NOT NULL", {"repository": args.repository}


def newest(args):
    where, variables = namespace(args)
    lines = psql([
        "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;",
        *ledger_checks("reader"),
        fail_unless(f"(SELECT count(DISTINCT publisher) FROM custom.seikika_publication"
                    f" WHERE portal = :'portal' AND {where}) <= 1",
                    "refused: more than one repository has published under this name; "
                    "pin --repository-id"),
        "SELECT json_build_object('publisher', publisher, 'generation', generation,"
        " 'attempt', attempt, 'attested_at', EXTRACT(EPOCH FROM attested_at),"
        " 'issuer', issuer, 'repository', repository, 'repository_id', repository_id,"
        " 'workflow', workflow, 'run_number', run_number, 'token', token,"
        " 'statement', statement, 'sha256', report_sha256,"
        " 'report', encode(report, 'base64'))"
        f" FROM custom.seikika_publication WHERE portal = :'portal' AND {where}"
        " ORDER BY sequence DESC LIMIT 1;",
    ], {"portal": args.portal, **variables})
    if not lines:
        raise Refused(f"no publication for portal {args.portal}")
    return json.loads(lines[-1])


def verify_row(row, portal, args, expected_repository=None, expected_id=None):
    """Check a stored publication against its digest, its statement and, when signed, GitHub's
    signature and the claims it carries. Return the report's bytes."""
    raw = base64.b64decode(row["report"])
    what = f"{portal} generation {row['generation']}"
    digest = hashlib.sha256(raw).hexdigest()
    if digest != row["sha256"] or row["statement"] != statement(portal, digest):
        raise Refused(f"{what} does not match its SHA-256")
    if row["token"] is None:
        attested = float(row["attested_at"])
    else:
        if row["issuer"] != args.issuer:
            raise Refused(f"{what} was signed by {row['issuer']}, not {args.issuer}")
        who = identity(verify_token(row["token"], args.issuer, audience(row["statement"])), args)
        stored = {"publisher": row["publisher"], "repository": row["repository"],
                  "repository_id": row["repository_id"], "generation": row["generation"],
                  "attempt": row["attempt"], "workflow": row["workflow"],
                  "run_number": row["run_number"]}
        if any(who[k] != v for k, v in stored.items()) or abs(
                who["attested_at"] - float(row["attested_at"])) > 1:
            raise Refused(f"{what}: its columns do not match its token")
        if expected_repository and who["repository"] != expected_repository:
            raise Refused(f"{what} was signed for {who['repository']}, not {expected_repository}")
        if expected_id and who["repository_id"] != expected_id:
            raise Refused(f"{what} was signed by repository {who['repository_id']}, "
                          f"not {expected_id}")
        attested = who["attested_at"]
    now = datetime.datetime.now(datetime.timezone.utc).timestamp()
    if attested > now + LEEWAY:
        raise Refused(f"{what} is dated in the future")
    if args.max_age and now - attested > seconds(args.max_age):
        raise Refused(f"{what} is older than {args.max_age}")
    return raw


def read(args):
    if not args.unsigned and not args.repository:
        raise Failed("give --repository OWNER/NAME (or --unsigned)")
    row = newest(args)
    raw = verify_row(row, args.portal, args, args.repository, args.repository_id)
    sys.stdout.buffer.write(raw)


def audit(args):
    """Verify every current publication, and that the rows DX queries match its report."""
    lines = psql([
        "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;",
        *ledger_checks("reader"),
        "SELECT json_build_object('portal', p.portal, 'publisher', p.publisher,"
        " 'generation', p.generation, 'attempt', p.attempt,"
        " 'attested_at', EXTRACT(EPOCH FROM p.attested_at), 'issuer', p.issuer,"
        " 'repository', p.repository, 'repository_id', p.repository_id,"
        " 'workflow', p.workflow, 'run_number', p.run_number, 'token', p.token,"
        " 'statement', p.statement, 'sha256', p.report_sha256,"
        " 'report', encode(p.report, 'base64'),"
        " 'rows', json_build_object("
        "  'seikika_scorecard', (SELECT COALESCE(json_agg(json_build_array(s.scorecard, s.title,"
        "    s.levels, s.level_count)), '[]') FROM custom.seikika_scorecard s"
        "    WHERE (s.publisher, s.portal, s.generation) = (p.publisher, p.portal, p.generation)),"
        "  'seikika_level', (SELECT COALESCE(json_agg(json_build_array(l.scorecard, l.entity,"
        "    l.entity_kind, l.entity_key, l.level, l.level_rank)), '[]') FROM custom.seikika_level l"
        "    WHERE (l.publisher, l.portal, l.generation) = (p.publisher, p.portal, p.generation)),"
        "  'seikika_rule_outcome', (SELECT COALESCE(json_agg(json_build_array(o.scorecard,"
        "    o.entity, o.rule, o.outcome, o.evidence)), '[]') FROM custom.seikika_rule_outcome o"
        "    WHERE (o.publisher, o.portal, o.generation) = (p.publisher, p.portal, p.generation))))"
        " FROM custom.seikika_v1_publications v JOIN custom.seikika_publication p"
        "  ON (p.publisher, p.portal, p.generation) = (v.publisher, v.portal, v.generation)"
        " WHERE v.current ORDER BY p.repository, p.portal;",
    ])
    problems, claimed = [], {}
    for line in lines:
        row = json.loads(line)
        name = f"{row['repository'] or 'unsigned'} {row['portal']}"
        if row["token"] is None:
            problems.append(f"{name}: unsigned")
        try:
            report = json.loads(verify_row(row, row["portal"], args))
        except Refused as e:
            problems.append(f"{name}: {e}")
            continue
        expected = {t: sorted(json.dumps(list(r)) for r in records)
                    for t, records in derived(report).items()}
        stored = {t: sorted(json.dumps(r) for r in records) for t, records in row["rows"].items()}
        for table in expected:
            if expected[table] != stored[table]:
                problems.append(f"{name}: custom.{table} does not match the signed report")
        for scorecard, entities in report["scores"].items():
            for entity in entities:
                claimed.setdefault((scorecard, entity), []).append(name)
        print(f"ok  {name} generation {row['generation']}", file=sys.stderr)
    for (scorecard, entity), names in sorted(claimed.items()):
        if len(names) > 1:
            problems.append(f"{entity} in {scorecard} is scored by {' and '.join(names)}")
    for problem in problems:
        print(f"problem  {problem}", file=sys.stderr)
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print(f"::warning title=DX publication::{problem}")
    if problems:
        raise Refused(f"{len(problems)} problem(s) in {len(lines)} current publication(s)")


def check(_args):
    """Compare the database with this script's contract: the ledger, then every relation's
    columns. Columns a newer migration appended are reported, not refused (a tolerant reader)."""
    lines = psql([
        "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;",
        *ledger_checks("reader"),
        f"SELECT json_build_object('ledger', (SELECT json_agg(json_build_object('id', id,"
        f" 'min_writer', min_writer, 'min_reader', min_reader, 'applied_by', applied_by)"
        f" ORDER BY id) FROM {LEDGER}), 'columns', (SELECT json_object_agg(table_name, columns)"
        " FROM (SELECT table_name, json_agg(json_build_array(column_name, data_type)"
        " ORDER BY ordinal_position) AS columns FROM information_schema.columns"
        " WHERE table_schema = 'custom' AND table_name LIKE 'seikika%' GROUP BY table_name) c));",
    ])
    found = json.loads(lines[-1])
    problems = []
    for relation, expected in COLUMNS.items():
        actual = [tuple(c) for c in (found["columns"] or {}).get(relation, [])]
        if actual[:len(expected)] != expected:
            problems.append(f"custom.{relation}: columns differ from contract {CONTRACT}")
        elif len(actual) > len(expected):
            names = ", ".join(c[0] for c in actual[len(expected):])
            print(f"note  custom.{relation} has newer columns: {names}", file=sys.stderr)
    for m in found["ledger"] or []:
        print(f"migration {m['id']}: min_writer {m['min_writer']}, min_reader "
              f"{m['min_reader']} ({m['applied_by']})", file=sys.stderr)
    newer = [m["id"] for m in found["ledger"] or [] if m["id"] > CONTRACT]
    if newer:
        print(f"note  migrations {newer} are newer than this script; it can still read and "
              "write", file=sys.stderr)
    if problems:
        raise Failed("; ".join(problems))
    print(f"contract {CONTRACT}: ok", file=sys.stderr)


def duration(value):
    if not DURATION.fullmatch(value):
        raise argparse.ArgumentTypeError("use a number and s, m, h or d (e.g. 7d)")
    return value


def seconds(value):
    match = DURATION.fullmatch(value)
    return int(match[1]) * {"s": 1, "m": 60, "h": 3600, "d": 86400}[match[2]]


def count(value):
    if not value.isdigit():
        raise argparse.ArgumentTypeError("use a whole number, 0 or more")
    return int(value)


def portal_name(value):
    if not NAME.fullmatch(value):
        raise argparse.ArgumentTypeError("a portal name is lowercase letters, digits, . _ and -")
    return value


def repository_name(value):
    if not REPOSITORY.fullmatch(value):
        raise argparse.ArgumentTypeError("use OWNER/NAME")
    return value


def issuer_url(value):
    if urllib.parse.urlsplit(value).scheme != "https" and not loopback(value):
        raise argparse.ArgumentTypeError("an issuer is an https URL")
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    policy = argparse.ArgumentParser(add_help=False)
    policy.add_argument("--issuer", type=issuer_url, default=GITHUB_ISSUER,
                        help=f"the OIDC issuer (default {GITHUB_ISSUER})")
    policy.add_argument("--ref", action="append",
                        help="a ref allowed to publish (repeatable; default refs/heads/main)")
    policy.add_argument("--event", action="append",
                        help="an event allowed to publish (repeatable; default push, "
                             "workflow_dispatch and schedule)")
    policy.add_argument("--workflow", help="the only workflow file allowed to publish, "
                                           "e.g. .github/workflows/seikika.yml")
    policy.add_argument("--max-age", type=duration,
                        help="refuse a publication signed longer ago than this (e.g. 7d)")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="compare the database with this script's contract")
    commands.add_parser("migrate", help="apply this script's migrations")
    p = commands.add_parser("publish", parents=[policy], help="store a report.json in DX")
    p.add_argument("report")
    p.add_argument("--portal", type=portal_name, help="default: the report's own portal name")
    p.add_argument("--keep", type=count, default=0, help="keep only the newest N generations")
    p.add_argument("--unsigned", action="store_true", help="outside GitHub Actions: no token")
    p.add_argument("--generation", type=count, help="with --unsigned: the generation number")
    r = commands.add_parser("read", parents=[policy], help="print a portal's newest report.json")
    r.add_argument("--portal", required=True, type=portal_name)
    r.add_argument("--repository", type=repository_name, help="OWNER/NAME that publishes it")
    r.add_argument("--repository-id", type=count, help="pin the repository's numeric id")
    r.add_argument("--unsigned", action="store_true", help="read unsigned publications")
    commands.add_parser("audit", parents=[policy], help="verify every current publication")
    args = parser.parse_args()
    if "ref" in args:
        args.ref = args.ref or ["refs/heads/main"]
        args.event = args.event or ["push", "workflow_dispatch", "schedule"]
    try:
        {"check": check, "migrate": lambda _: psql(migrate_sql()), "publish": publish,
         "read": read, "audit": audit}[args.command](args)
    except Refused as e:
        print(f"seikika-dx: {e}", file=sys.stderr)
        return 1
    except (Failed, OSError) as e:
        print(f"seikika-dx: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
