#!/usr/bin/env python3
"""Carry Seikika report publications through DX custom tables.

A fitting between two tools, not part of Seikika: Seikika knows nothing of DX, and DX knows
nothing of Seikika. DX custom tables are ordinary Postgres tables in the `custom` schema of a
DX Data Cloud database (https://docs.getdx.com/custom-tables/), which every team's workflow
shares. Two Seikika capabilities do the hard parts, so this script stays an adapter:

* Identity. `seikika report` stamps `publication.publisher` when the portal declares
  `portal.identity` (docs/design/portal-identity.md). In GitHub Actions, the GitHub provider
  verifies GitHub's OIDC token and drops it, so no credential reaches the database. Rows are
  keyed by that publisher, and the organization's manifest pins each source's publisher.
* Contract. schema-contract.yaml, next to this script, declares the tables, the views and an
  append-only list of migrations (docs/design/schema-contracts.md). `seikika contract migrate`
  applies them, and each transaction here starts with `seikika contract guard`, so a client
  the database no longer admits stops instead of writing rows a newer reader misreads.

    seikika_dx.py publish REPORT [--keep N]
        Store REPORT (a `seikika report -o web` report.json that names its publisher) and its
        scorecard levels and rule outcomes as rows that DX can query.
    seikika_dx.py read --portal NAME --publisher ID
        Print the publisher's newest publication of a portal, byte for byte. A Seikika parent
        runs this as a `federation.reportSources` command.
    seikika_dx.py audit
        Check every current publication, and that its rows match its report.

The connection string comes from DX_DATACLOUD_URL (a DX DB user's URL: read_write to publish,
read is enough otherwise). It reaches psql through libpq's PG* variables, never a command line.
SEIKIKA names the seikika binary (default: seikika on PATH).
Exit status: 0 on success (and when a newer run has already published), 1 when a publication is
missing, refused or tampered with, or the contract refuses this client, 2 on a usage or
connection error.
"""

import argparse
import base64
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.parse
from pathlib import Path

ENV_URL = "DX_DATACLOUD_URL"
CONTRACT = Path(__file__).resolve().parent / "schema-contract.yaml"
LEDGER = "custom.seikika_dx_migrations"
MAX_REPORT = 16 * 1024 * 1024  # the most a Seikika parent accepts from one child
NAME = re.compile(r"[a-z0-9][a-z0-9._-]{0,62}")
# Seikika's portal identity, provider:authority/subject; the table checks the same pattern.
PUBLISHER = re.compile(r"[a-z][a-z0-9-]{0,39}:[a-z0-9.:-]+/[A-Za-z0-9._-]+")
NUMBER = re.compile(r"[1-9][0-9]{0,17}")
PREFIX = "seikika-dx: "
# The columns `publish` copies into each table, after its publisher, portal and generation.
COPY_COLUMNS = {
    "seikika_publication": "attempt via repository ref workflow event run_number commit_sha "
    "report_sha256 report",
    "seikika_scorecard": "scorecard title levels level_count",
    "seikika_level": "scorecard entity entity_kind entity_key level level_rank",
    "seikika_rule_outcome": "scorecard entity rule outcome evidence",
}


class Refused(Exception):
    """A publication is missing, refused or tampered with, or the contract refuses (exit 1)."""


class Failed(Exception):
    """A usage or connection error (exit 2)."""


class Stale(Exception):
    """A newer run of the same workflow has already published (exit 0)."""


# --- Postgres and the contract ------------------------------------------------------------------


def database_url():
    url = os.environ.get(ENV_URL, "")
    if not url:
        raise Failed(f"set {ENV_URL} to a DX DB user's connection string")
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("postgres", "postgresql") or not parts.hostname:
        raise Failed(
            f"{ENV_URL} must be a postgres://user:password@host:port/database URL"
        )
    return parts


def libpq_env():
    """The PG* variables for psql, from the DX connection string in DX_DATACLOUD_URL."""
    parts = database_url()
    query = dict(urllib.parse.parse_qsl(parts.query))
    env = {
        k: v for k, v in os.environ.items() if not k.startswith("PG") and k != ENV_URL
    }
    env.update(
        {
            "PGHOST": parts.hostname,
            "PGPORT": str(parts.port or 5432),
            "PGUSER": urllib.parse.unquote(parts.username or ""),
            "PGPASSWORD": urllib.parse.unquote(parts.password or ""),
            "PGDATABASE": urllib.parse.unquote(parts.path.lstrip("/")) or "postgres",
            # DX serves its database over TLS; a local stand-in can say sslmode=disable.
            # require encrypts but takes any certificate: say sslmode=verify-full and
            # sslrootcert=system (libpq 16) for one the system trusts, for this host.
            "PGSSLMODE": query.get("sslmode", "require"),
            "PGCONNECT_TIMEOUT": query.get("connect_timeout", "15"),
            "PGAPPNAME": "seikika-dx",
            "PGOPTIONS": "-c statement_timeout=300000 -c lock_timeout=60000"
            " -c idle_in_transaction_session_timeout=300000",
        }
    )
    if query.get("sslrootcert"):
        env["PGSSLROOTCERT"] = query["sslrootcert"]
    return env


def redact(message, env):
    """An error without the database's host, user and password, because a parent may put it
    in a public report as the source's error."""
    for key in ("PGPASSWORD", "PGHOST", "PGUSER"):
        if env.get(key):
            message = message.replace(env[key], f"<{key[2:].lower()}>")
    return message


def seikika(*args, env=None):
    """Run `seikika contract ...` on this script's contract; return (exit code, stdout, stderr)."""
    argv = [os.environ.get("SEIKIKA", "seikika"), "contract", *args]
    try:
        done = subprocess.run(
            argv, capture_output=True, text=True, env=env, timeout=300, check=False
        )
    except FileNotFoundError as e:
        raise Failed(
            f"{argv[0]} is not installed (actions/setup puts it on PATH)"
        ) from e
    except subprocess.TimeoutExpired as e:
        raise Failed("seikika contract did not finish within 300 s") from e
    return done.returncode, done.stdout, done.stderr


def guard(role):
    """The SQL each transaction starts with: the contract's lock, held shared, and assertions
    that the database's ledger still admits this script's contract as ROLE."""
    code, out, err = seikika("guard", str(CONTRACT), "--as", role)
    if code != 0:
        raise Failed(f"seikika contract guard: {err.strip()}")
    return out.splitlines()


def migrate():
    """Apply the contract's missing migrations, in a transaction of its own, then verify the
    database as a writer. Sqlx connects like psql: TLS unless the URL says otherwise."""
    parts = database_url()
    env = libpq_env()
    query = dict(urllib.parse.parse_qsl(parts.query))
    if "sslmode" not in query:
        query["sslmode"] = "require"
    # libpq's word for the system's trusted roots; sqlx reads a file there, and trusts the
    # system's roots when none is named.
    if query.get("sslrootcert") == "system":
        del query["sslrootcert"]
    env[ENV_URL] = urllib.parse.urlunsplit(
        parts._replace(query=urllib.parse.urlencode(query))
    )
    code, out, err = seikika(
        "migrate", str(CONTRACT), "--database-url-env", ENV_URL, env=env
    )
    said = redact((out + err).strip(), env)
    if code == 1:
        raise Refused(f"the contract refuses this client: {said}")
    if code != 0:
        raise Failed(f"seikika contract migrate: {said}")


def psql(lines, variables=None):
    """Run SQL in one transaction and return psql's unaligned, tuples-only output lines."""
    argv = (
        "psql --no-psqlrc --quiet --no-align --tuples-only --single-transaction".split()
    )
    argv += ["--set", "ON_ERROR_STOP=1", "--file", "-"]
    for key, value in (variables or {}).items():
        argv += ["--set", f"{key}={value}"]
    env = libpq_env()
    try:
        done = subprocess.run(
            argv,
            input="\n".join(lines) + "\n",
            capture_output=True,
            text=True,
            env=env,
            timeout=600,
            check=False,
        )
    except FileNotFoundError as e:
        raise Failed("psql is not installed (apt-get install postgresql-client)") from e
    except subprocess.TimeoutExpired as e:
        raise Failed("psql did not finish within 600 s") from e
    if done.returncode != 0:
        error = redact(done.stderr.strip(), env)
        if f"{LEDGER} does not exist" in error:
            raise Refused(f"nothing is published yet: {LEDGER} does not exist")
        contract = re.search(r'seikika-contract: ([^"]*)', error)
        if contract:
            raise Refused(f"the contract refuses this client: {contract[1]}")
        ours = re.search(re.escape(PREFIX) + r'(stale|refused): ([^"]*)', error)
        if ours and ours[1] == "stale":
            raise Stale(ours[2])
        if ours:
            raise Refused(ours[2])
        raise Failed(f"psql failed: {error}")
    return [line for line in done.stdout.splitlines() if line.strip()]


def fail_unless(condition, message):
    """SQL that aborts the transaction with MESSAGE unless CONDITION holds, without PL/pgSQL,
    which a DX DB user may not be allowed to use (the same form as the contract's guard)."""
    quoted = (PREFIX + message).replace("'", "''").replace('"', "")
    return f"SELECT (CASE WHEN ({condition}) THEN NULL ELSE '{quoted}' END)::integer;"


def copy_text(value):
    """One field in COPY's text format: \\N for NULL, bytes as bytea hex, and backslash and
    control characters escaped."""
    if value is None:
        return r"\N"
    if isinstance(value, bytes):
        return "\\\\x" + value.hex()
    text = str(value)
    return (
        text.replace("\\", "\\\\")
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
    )


def sql_literal(value):
    return "'" + str(value).replace("'", "''") + "'"


# --- The report and its rows --------------------------------------------------------------------


def load_report(path):
    with open(path, "rb") as f:
        raw = f.read(MAX_REPORT + 1)
    if len(raw) > MAX_REPORT:
        raise Failed(
            f"{path} is over {MAX_REPORT} bytes, more than a Seikika parent accepts"
        )
    try:
        report = json.loads(raw)
    except ValueError as e:
        raise Failed(f"{path} is not JSON: {e}") from e
    if not isinstance(report, dict) or not isinstance(report.get("scores"), dict):
        raise Failed(f"{path} is not a Seikika report (no scores)")
    return raw, report


def publisher_of(report):
    """`publication.publisher` as (id, via, attributes), or None when the report names none."""
    said = (report.get("publication") or {}).get("publisher")
    if not isinstance(said, dict):
        return None
    pid, via, attributes = said.get("id"), said.get("via"), said.get("attributes") or {}
    if not isinstance(pid, str) or not PUBLISHER.fullmatch(pid):
        raise Failed(f"publication.publisher.id {pid!r} is not a portal identity")
    if not isinstance(via, str) or not re.fullmatch(r"[a-z][a-z0-9-]{0,62}", via):
        raise Failed(f"publication.publisher.via {via!r} is malformed")
    if not isinstance(attributes, dict) or not all(
        isinstance(k, str) and isinstance(v, str) and len(v) <= 1024
        for k, v in attributes.items()
    ):
        raise Failed("publication.publisher.attributes must map names to short strings")
    return pid, via, attributes


def number(attributes, name):
    value = attributes.get(name)
    return int(value) if value and NUMBER.fullmatch(value) else None


def derived(report):
    """The scorecards, levels and rule outcomes of every scored entity in a report, without the
    publication's key. The writer stores these; `audit` recomputes them to find drift."""
    scorecards, levels, outcomes = [], [], []
    definitions = report.get("scorecards") or {}
    for scorecard, entities in sorted(report["scores"].items()):
        definition = definitions.get(scorecard) or {}
        order = [str(level) for level in definition.get("levels") or []]
        scorecards.append(
            (scorecard, definition.get("title"), json.dumps(order), len(order))
        )
        for entity, score in sorted((entities or {}).items()):
            kind, _, key = entity.partition(":")
            level = (score or {}).get("level") or "none"
            rank = order.index(level) + 1 if level in order else 0
            levels.append((scorecard, entity, kind, key or entity, level, rank))
            evidence = score.get("evidence") or {}
            for rule, outcome in sorted((score.get("rules") or {}).items()):
                said = evidence.get(rule)
                outcomes.append(
                    (
                        scorecard,
                        entity,
                        rule,
                        str(outcome),
                        json.dumps(said) if said else None,
                    )
                )
    return {
        "seikika_scorecard": scorecards,
        "seikika_level": levels,
        "seikika_rule_outcome": outcomes,
    }


# --- Commands -----------------------------------------------------------------------------------


def publish(args):
    raw, report = load_report(args.report)
    portal = (report.get("publication") or {}).get("portal")
    if not isinstance(portal, str) or not NAME.fullmatch(portal):
        raise Failed(f"{args.report} names no valid publication.portal")
    who = publisher_of(report)
    if who is None:
        raise Refused(
            f"{args.report} names no publisher: set `portal.identity` in the portal's "
            "seikika.yaml (for GitHub Actions, `identity: {provider: github}`) and "
            "build it again"
        )
    publisher, via, attributes = who
    digest = hashlib.sha256(raw).hexdigest()
    # The generation is the CI run, so a re-run (a new attempt) replaces its earlier attempt.
    # A provider without numeric runs gets one per distinct report: the first 63 bits of its
    # SHA-256, so publishing the same bytes again is a no-op.
    generation = number(attributes, "run") or int(digest[:16], 16) >> 1 or 1
    attempt = number(attributes, "attempt") or 1
    run_number = number(attributes, "runNumber")
    key = (publisher, portal, generation)
    repository, ref, workflow, event, sha = map(
        attributes.get, ("repository", "ref", "workflow", "event", "sha")
    )
    row = (
        *key,
        attempt,
        via,
        repository,
        ref,
        workflow,
        event,
        run_number,
        sha,
        digest,
        raw,
    )
    rows = {"seikika_publication": [row]}
    for table, records in derived(report).items():
        rows[table] = [(*key, *r) for r in records]
    migrate()  # its own transaction: a migration takes the contract's lock exclusively
    where = "publisher = :'publisher' AND portal = :'portal'"
    script = [
        *guard("writer"),
        "SELECT pg_advisory_xact_lock(hashtextextended("
        "'seikika-dx:' || :'publisher' || '/' || :'portal', 0));",
    ]
    if run_number and workflow:
        # A run that finishes after a newer run of the same workflow has published is stale.
        script.append(
            fail_unless(
                f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
                " AND workflow = :'workflow' AND run_number > :run_number)",
                "stale: a newer run of this workflow has already published",
            )
        )
    script += [
        fail_unless(
            f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
            " AND generation = :generation AND attempt > :attempt)",
            "stale: a later attempt of this run has already published",
        ),
        fail_unless(
            f"NOT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
            " AND generation = :generation AND attempt = :attempt"
            " AND report_sha256 <> :'sha256')",
            "refused: this attempt already published a different report",
        ),
        f"SELECT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE {where}"
        " AND generation = :generation AND attempt = :attempt) AS already \\gset",
        "\\if :already",
        "\\echo already published",
        "\\else",
        # A re-run replaces the earlier attempt; the foreign keys remove its rows.
        f"DELETE FROM custom.seikika_publication WHERE {where} AND generation = :generation;",
    ]
    with tempfile.TemporaryDirectory(prefix="seikika-dx-") as tmp:
        for table, records in rows.items():
            path = os.path.join(tmp, f"{table}.tsv")
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                for record in records:
                    f.write("\t".join(copy_text(v) for v in record) + "\n")
            script.append(
                f"\\copy custom.{table} (publisher, portal, generation, "
                f"{', '.join(COPY_COLUMNS[table].split())}) "
                f"FROM {sql_literal(path)}"
            )
        script.append("\\endif")
        if args.keep:
            script.append(
                f"DELETE FROM custom.seikika_publication WHERE {where} AND generation NOT IN ("
                f"SELECT generation FROM custom.seikika_publication WHERE {where}"
                " ORDER BY sequence DESC LIMIT :keep);"
            )
        variables = {
            "publisher": publisher,
            "portal": portal,
            "generation": generation,
            "attempt": attempt,
            "sha256": digest,
            "keep": args.keep,
            "workflow": workflow or "",
            "run_number": run_number or 0,
        }
        try:
            done = psql(script, variables)
        except Stale as e:
            print(f"{PREFIX}not published: {e}", file=sys.stderr)
            return
    if "already published" in done:
        print(
            f"{portal} generation {generation} attempt {attempt} was already published with "
            "this report",
            file=sys.stderr,
        )
        return
    print(
        f"published {portal} as {publisher} ({via}) generation {generation} attempt "
        f"{attempt}: {len(rows['seikika_level'])} levels, "
        f"{len(rows['seikika_rule_outcome'])} rule outcomes",
        file=sys.stderr,
    )


def check_bytes(raw, sha256, publisher, what):
    """A stored report's bytes must match their digest and name the row's publisher, so a store
    editor who relabels a row, or edits its bytes, is refused."""
    if hashlib.sha256(raw).hexdigest() != sha256:
        raise Refused(f"{what} does not match its SHA-256")
    try:
        who = publisher_of(json.loads(raw))
    except (ValueError, AttributeError, Failed) as e:
        raise Refused(f"{what} is not a report naming its publisher") from e
    if who is None or who[0] != publisher:
        raise Refused(
            f"{what} is stored under {publisher} but its report names "
            f"{who[0] if who else 'no publisher'}"
        )
    return raw


def read(args):
    lines = psql(
        [
            *guard("reader"),
            "SELECT json_build_object('generation', generation, 'sha256', report_sha256,"
            " 'report', encode(report, 'base64')) FROM custom.seikika_publication"
            " WHERE publisher = :'publisher' AND portal = :'portal'"
            " ORDER BY sequence DESC LIMIT 1;",
        ],
        {"publisher": args.publisher, "portal": args.portal},
    )
    if not lines:
        raise Refused(f"{args.publisher} has published no portal {args.portal}")
    row = json.loads(lines[-1])
    what = f"{args.portal} generation {row['generation']}"
    raw = base64.b64decode(row["report"])
    sys.stdout.buffer.write(check_bytes(raw, row["sha256"], args.publisher, what))


def audit(_args):
    """Check every current publication, that the rows DX queries match its report, and that no
    entity is scored by more than one publisher."""
    same = (
        "(t.publisher, t.portal, t.generation) = (p.publisher, p.portal, p.generation)"
    )
    stored = ", ".join(
        f"'{table}', (SELECT COALESCE(json_agg(json_build_array(t."
        + ", t.".join(columns.split())
        + f")), '[]') FROM custom.{table} t WHERE {same})"
        for table, columns in COPY_COLUMNS.items()
        if table != "seikika_publication"
    )
    lines = psql(
        [
            *guard("reader"),
            "SELECT json_build_object('publisher', p.publisher, 'portal', p.portal,"
            " 'generation', p.generation, 'sha256', p.report_sha256,"
            f" 'report', encode(p.report, 'base64'), 'rows', json_build_object({stored}))"
            " FROM custom.seikika_v1_publications v JOIN custom.seikika_publication p"
            "  ON (p.publisher, p.portal, p.generation) = (v.publisher, v.portal, v.generation)"
            " WHERE v.current ORDER BY p.publisher, p.portal;",
        ]
    )
    problems, claimed = [], {}
    for line in lines:
        row = json.loads(line)
        name = f"{row['publisher']} {row['portal']}"
        try:
            raw = check_bytes(
                base64.b64decode(row["report"]),
                row["sha256"],
                row["publisher"],
                f"generation {row['generation']}",
            )
        except Refused as e:
            problems.append(f"{name}: {e}")
            continue
        report = json.loads(raw)
        expected = {
            t: sorted(json.dumps(list(r)) for r in records)
            for t, records in derived(report).items()
        }
        stored = {
            t: sorted(json.dumps(r) for r in records)
            for t, records in row["rows"].items()
        }
        for table in expected:
            if expected[table] != stored[table]:
                problems.append(
                    f"{name}: custom.{table} does not match the stored report"
                )
        for scorecard, entities in report["scores"].items():
            for entity in entities:
                claimed.setdefault((scorecard, entity), set()).add(row["publisher"])
        print(f"ok  {name} generation {row['generation']}", file=sys.stderr)
    for (scorecard, entity), publishers in sorted(claimed.items()):
        if len(publishers) > 1:
            problems.append(
                f"{entity} in {scorecard} is scored by {' and '.join(sorted(publishers))}"
            )
    for problem in problems:
        print(f"problem  {problem}", file=sys.stderr)
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print(f"::warning title=DX publication::{problem}")
    if problems:
        raise Refused(
            f"{len(problems)} problem(s) in {len(lines)} current publication(s)"
        )


def pattern(regex, what):
    def parse(value):
        if not regex.fullmatch(value):
            raise argparse.ArgumentTypeError(f"not {what}")
        return value

    return parse


def count(value):
    if not value.isdigit():
        raise argparse.ArgumentTypeError("use a whole number, 0 or more")
    return int(value)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("publish", help="store a report.json in DX")
    p.add_argument("report")
    p.add_argument(
        "--keep", type=count, default=0, help="keep only the newest N generations"
    )
    r = commands.add_parser(
        "read", help="print a publisher's newest report.json of a portal"
    )
    r.add_argument("--portal", required=True, type=pattern(NAME, "a portal name"))
    r.add_argument(
        "--publisher",
        required=True,
        help="e.g. github:github.com/812345601",
        type=pattern(PUBLISHER, "a portal identity, provider:authority/subject"),
    )
    commands.add_parser("audit", help="check every current publication and its rows")
    args = parser.parse_args()
    try:
        {"publish": publish, "read": read, "audit": audit}[args.command](args)
    except Refused as e:
        print(f"{PREFIX}{e}", file=sys.stderr)
        return 1
    except (Failed, OSError) as e:
        print(f"{PREFIX}{e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
