#!/usr/bin/env python3
"""Carry Seikika report publications through DX custom tables.

A fitting between two tools, not part of Seikika: Seikika knows nothing of DX, and DX knows
nothing of Seikika. DX custom tables are ordinary Postgres tables in the `custom` schema of a
DX Data Cloud database (https://docs.getdx.com/custom-tables/). This script writes to them and
reads them with `psql` and the Python standard library, so it runs on a GitHub-hosted Ubuntu
runner with nothing installed.

    seikika_dx.py schema
        Create the tables and indexes if they are missing (publish does this too).
    seikika_dx.py publish REPORT --portal NAME [--generation N] [--keep N]
        Store REPORT (a `seikika report -o web` report.json) as generation N of portal NAME,
        with its scorecard levels and rule outcomes as rows DX scorecard checks and Data Studio
        can query. In GitHub Actions N defaults to GITHUB_RUN_NUMBER.
    seikika_dx.py read --portal NAME [--max-age DURATION]
        Print the newest generation of NAME's report, byte for byte, after checking its
        SHA-256. A Seikika parent runs this as a `federation.reportSources` command.

The connection string comes from DX_DATACLOUD_URL (a DX DB user's URL: read_write to publish,
read is enough to read). It is handed to psql through libpq's PG* variables, never on a command
line. Exit status: 0 on success, 1 when the data is missing, stale or fails its digest, 2 on a
usage or connection error.
"""

import argparse
import base64
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.parse

ENV_URL = "DX_DATACLOUD_URL"
TABLES = ("seikika_publications", "seikika_levels", "seikika_rule_outcomes")

# Only CREATE ... IF NOT EXISTS, so it is safe to run on every publish. The advisory lock keeps
# two repositories that publish at the same moment from racing to create the same table.
SCHEMA = """
SELECT pg_advisory_xact_lock(hashtext('seikika_dx_schema'));
CREATE TABLE IF NOT EXISTS custom.seikika_publications (
  portal       TEXT        NOT NULL,
  generation   BIGINT      NOT NULL,
  published_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  as_of        TIMESTAMPTZ,
  source       TEXT,
  commit_sha   TEXT,
  sha256       TEXT        NOT NULL,
  report       TEXT        NOT NULL,
  PRIMARY KEY (portal, generation)
);
CREATE TABLE IF NOT EXISTS custom.seikika_levels (
  portal      TEXT    NOT NULL,
  generation  BIGINT  NOT NULL,
  scorecard   TEXT    NOT NULL,
  entity      TEXT    NOT NULL,
  entity_kind TEXT    NOT NULL,
  entity_key  TEXT    NOT NULL,
  level       TEXT    NOT NULL,
  level_rank  INTEGER NOT NULL,
  PRIMARY KEY (portal, generation, scorecard, entity)
);
CREATE TABLE IF NOT EXISTS custom.seikika_rule_outcomes (
  portal      TEXT   NOT NULL,
  generation  BIGINT NOT NULL,
  scorecard   TEXT   NOT NULL,
  entity      TEXT   NOT NULL,
  entity_key  TEXT   NOT NULL,
  rule        TEXT   NOT NULL,
  outcome     TEXT   NOT NULL,
  evidence    TEXT,
  PRIMARY KEY (portal, generation, scorecard, entity, rule)
);
CREATE INDEX IF NOT EXISTS seikika_levels_entity_key
  ON custom.seikika_levels (entity_key, scorecard);
CREATE INDEX IF NOT EXISTS seikika_rule_outcomes_entity_key
  ON custom.seikika_rule_outcomes (entity_key, scorecard, rule);
"""

COLUMNS = {
    "seikika_publications": (
        "portal", "generation", "as_of", "source", "commit_sha", "sha256", "report"),
    "seikika_levels": (
        "portal", "generation", "scorecard", "entity", "entity_kind", "entity_key", "level",
        "level_rank"),
    "seikika_rule_outcomes": (
        "portal", "generation", "scorecard", "entity", "entity_key", "rule", "outcome",
        "evidence"),
}

NAME = re.compile(r"[a-z0-9][a-z0-9._-]{0,62}")
DURATION = re.compile(r"(\d+)([smhd])")


class Refused(Exception):
    """The data is missing, stale or does not match its digest (exit 1)."""


class Failed(Exception):
    """A usage or connection error (exit 2)."""


def libpq_env():
    """The PG* variables for psql, from the DX connection string in DX_DATACLOUD_URL."""
    url = os.environ.get(ENV_URL, "")
    if not url:
        raise Failed(f"set {ENV_URL} to a DX DB user's connection string")
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("postgres", "postgresql") or not parts.hostname:
        raise Failed(f"{ENV_URL} must be a postgres://user:password@host:port/database URL")
    query = dict(urllib.parse.parse_qsl(parts.query))
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith("PG") and key != ENV_URL
    }
    env.update({
        "PGHOST": parts.hostname,
        "PGPORT": str(parts.port or 5432),
        "PGUSER": urllib.parse.unquote(parts.username or ""),
        "PGPASSWORD": urllib.parse.unquote(parts.password or ""),
        "PGDATABASE": urllib.parse.unquote(parts.path.lstrip("/")) or "postgres",
        # DX serves its database over TLS; a local stand-in can say sslmode=disable.
        "PGSSLMODE": query.get("sslmode", "require"),
        "PGCONNECT_TIMEOUT": query.get("connect_timeout", "15"),
        "PGAPPNAME": "seikika-dx",
    })
    return env


def psql(script, variables=None):
    """Run SQL in one transaction (-1) and return psql's unaligned, tuples-only output."""
    argv = ["psql", "--no-psqlrc", "--quiet", "--no-align", "--tuples-only",
            "--single-transaction", "--set", "ON_ERROR_STOP=1", "--file", "-"]
    for key, value in (variables or {}).items():
        argv += ["--set", f"{key}={value}"]
    try:
        done = subprocess.run(argv, input=script, capture_output=True, text=True,
                              env=libpq_env(), timeout=120, check=False)
    except FileNotFoundError as e:
        raise Failed("psql is not installed (apt-get install postgresql-client)") from e
    except subprocess.TimeoutExpired as e:
        raise Failed("psql did not finish within 120 s") from e
    if done.returncode != 0:
        raise Failed(f"psql failed: {redact(done.stderr.strip())}")
    return done.stdout


def redact(message):
    """psql's error without the database's host and user, which a parent may put in a public
    report as the source's error."""
    env = libpq_env()
    for key in ("PGPASSWORD", "PGHOST", "PGUSER"):
        if env[key]:
            message = message.replace(env[key], f"<{key[2:].lower()}>")
    return message


def copy_text(value):
    """One field in COPY's text format: \\N for NULL, with backslash and control characters escaped."""
    if value is None:
        return r"\N"
    text = str(value)
    return (text.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r")
            .replace("\t", "\\t"))


def rows(report, portal, generation):
    """The levels and rule outcomes of every scored entity in the portal's own report."""
    levels, outcomes = [], []
    scorecards = report.get("scorecards") or {}
    for scorecard, entities in sorted((report.get("scores") or {}).items()):
        order = (scorecards.get(scorecard) or {}).get("levels") or []
        for entity, score in sorted(entities.items()):
            kind, _, key = entity.partition(":")
            level = score.get("level") or "none"
            rank = order.index(level) + 1 if level in order else 0
            levels.append((portal, generation, scorecard, entity, kind, key, level, rank))
            evidence = score.get("evidence") or {}
            for rule, outcome in sorted((score.get("rules") or {}).items()):
                said = evidence.get(rule)
                outcomes.append((portal, generation, scorecard, entity, key, rule, outcome,
                                 json.dumps(said) if said else None))
    return levels, outcomes


def as_of(report):
    stamp = (report.get("publication") or {}).get("asOf")
    if stamp is None:
        return None
    if not isinstance(stamp, str):
        raise Failed(f"publication.asOf is not a timestamp: {stamp!r}")
    try:
        datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00"))
    except ValueError as e:
        raise Failed(f"publication.asOf is not a timestamp: {stamp!r}") from e
    return stamp


def publish(args):
    with open(args.report, "rb") as f:
        raw = f.read()
    try:
        report = json.loads(raw)
    except ValueError as e:
        raise Failed(f"{args.report} is not JSON: {e}") from e
    if not isinstance(report, dict) or "scores" not in report:
        raise Failed(f"{args.report} is not a Seikika report (no scores)")
    generation = args.generation if args.generation is not None else os.environ.get(
        "GITHUB_RUN_NUMBER")
    if not generation or not str(generation).isdigit():
        raise Failed("give --generation N (a GitHub Actions run sets GITHUB_RUN_NUMBER)")
    generation = int(generation)
    server, repository, run = (os.environ.get(k) for k in
                               ("GITHUB_SERVER_URL", "GITHUB_REPOSITORY", "GITHUB_RUN_ID"))
    source = args.source or (f"{server}/{repository}/actions/runs/{run}" if run else None)
    commit = args.commit or os.environ.get("GITHUB_SHA")
    text = raw.decode("utf-8")
    levels, outcomes = rows(report, args.portal, generation)
    data = {
        "seikika_publications": [(args.portal, generation, as_of(report), source, commit,
                                  hashlib.sha256(raw).hexdigest(), text)],
        "seikika_levels": levels,
        "seikika_rule_outcomes": outcomes,
    }
    with tempfile.TemporaryDirectory(prefix="seikika-dx-") as tmp:
        script = [SCHEMA]
        # A re-run of the same generation replaces it, so publishing is idempotent.
        script += [f"DELETE FROM custom.{t} WHERE portal = :'portal' AND generation = :generation;"
                   for t in TABLES]
        for table, records in data.items():
            path = os.path.join(tmp, f"{table}.tsv")
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                for record in records:
                    f.write("\t".join(copy_text(v) for v in record) + "\n")
            # psql reads a quote inside a quoted backslash-command argument as two quotes.
            quoted = path.replace("'", "''")
            script.append(f"\\copy custom.{table} ({', '.join(COLUMNS[table])}) FROM '{quoted}'")
        if args.keep:
            script += [
                f"DELETE FROM custom.{t} WHERE portal = :'portal' AND generation NOT IN ("
                "SELECT generation FROM custom.seikika_publications WHERE portal = :'portal' "
                "ORDER BY generation DESC LIMIT :keep);"
                for t in reversed(TABLES)]
        psql("\n".join(script) + "\n",
             {"portal": args.portal, "generation": generation, "keep": args.keep})
    print(f"published {args.portal} generation {generation}: {len(levels)} levels, "
          f"{len(outcomes)} rule outcomes", file=sys.stderr)


def duration(value):
    """An argparse type: a number and s, m, h or d, kept as written for messages."""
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


def read(args):
    out = psql(
        "SELECT json_build_object('generation', generation, 'sha256', sha256,"
        " 'age', EXTRACT(EPOCH FROM NOW() - published_at),"
        " 'report', encode(convert_to(report, 'UTF8'), 'base64'))"
        " FROM custom.seikika_publications WHERE portal = :'portal'"
        " ORDER BY generation DESC LIMIT 1;\n",
        {"portal": args.portal})
    if not out.strip():
        raise Refused(f"no publication for portal {args.portal}")
    row = json.loads(out)
    raw = base64.b64decode(row["report"])
    if hashlib.sha256(raw).hexdigest() != row["sha256"]:
        raise Refused(f"{args.portal} generation {row['generation']} does not match its SHA-256")
    if args.max_age and row["age"] > seconds(args.max_age):
        raise Refused(f"{args.portal} generation {row['generation']} is older than "
                      f"{args.max_age}")
    sys.stdout.buffer.write(raw)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("schema", help="create the custom tables if missing")
    p = commands.add_parser("publish", help="store a report.json in DX")
    p.add_argument("report")
    p.add_argument("--portal", required=True, type=portal_name)
    p.add_argument("--generation", type=count, help="default: GITHUB_RUN_NUMBER")
    p.add_argument("--source", help="where it came from (default: the GitHub Actions run URL)")
    p.add_argument("--commit", help="the commit it scored (default: GITHUB_SHA)")
    p.add_argument("--keep", type=count, default=0, help="keep only the newest N generations")
    r = commands.add_parser("read", help="print a portal's newest report.json")
    r.add_argument("--portal", required=True, type=portal_name)
    r.add_argument("--max-age", type=duration, help="refuse a publication older than this (e.g. 7d)")
    args = parser.parse_args()

    try:
        if args.command == "schema":
            psql(SCHEMA)
        elif args.command == "publish":
            publish(args)
        else:
            read(args)
    except Refused as e:
        print(f"seikika-dx: {e}", file=sys.stderr)
        return 1
    except (Failed, OSError) as e:
        print(f"seikika-dx: {e}", file=sys.stderr)
        return 2
    return 0


def portal_name(value):
    if not NAME.fullmatch(value):
        raise argparse.ArgumentTypeError("a portal name is lowercase letters, digits, . _ and -")
    return value


if __name__ == "__main__":
    sys.exit(main())
