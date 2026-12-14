"""An isolated, socket-only PostgreSQL cluster and release catalog checks."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import time
from urllib.parse import quote


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROFILE = json.loads((HERE / "profile.json").read_text())
CANDIDATE = ROOT / "target/debug"
PORTAL = ROOT / "examples/reference-portal"


class Mismatch(RuntimeError):
    """A measured contradiction. Missing tooling and incomplete probes use ordinary errors."""


def expect(ok, detail):
    if not ok:
        raise Mismatch(detail)


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def run(*args, env=None, stdin=None, timeout=60, cwd=ROOT):
    result = subprocess.run(args, env=env, cwd=cwd, input=stdin, timeout=timeout,
                            capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f"{Path(args[0]).name} failed ({result.returncode}): {result.stderr[-1500:]}")
    return result.stdout


@contextmanager
def cluster():
    with TemporaryDirectory(prefix="pg-review-") as folder:
        # Never inherit libpq defaults, production URLs, PATs, cloud credentials or proxies.
        env = dict(PATH=os.environ["PATH"], HOME=folder, LC_ALL="C", PGHOST=folder,
                   PGUSER="review", PGDATABASE="postgres", SEIKIKA_CONNECTORS="off")
        require(run("postgres", "--version", env=env).split()[2].split(".")[0]
                == str(PROFILE["postgres_major"]), "unexpected PostgreSQL major")
        data = Path(folder) / "data"
        run("initdb", "-U", "postgres", "-A", "trust", "--no-locale", "-E", "UTF8", "-D", data, env=env)
        run("pg_ctl", "-D", data, "-o", f"-k {folder} -c listen_addresses=''",
            "-l", Path(folder) / "server.log", "-w", "start", env=env)
        try:
            sql(dict(env, PGUSER="postgres"), "CREATE ROLE review LOGIN;")
            yield env
        finally:
            run("pg_ctl", "-D", data, "-m", "fast", "-w", "stop", env=env)


def database(env, name):
    run("createdb", "-O", "review", name, env=dict(env, PGUSER="postgres"))
    url = f"postgres://review@localhost/{name}?host={quote(env['PGHOST'], safe='')}&sslmode=disable"
    return dict(env, PGDATABASE=name, DATABASE_URL=url, DX_DATACLOUD_URL=url,
                SEIKIKA_STATE_DIR=str(Path(env["HOME"]) / name))


def sql(db, statement):
    return run("psql", "-XqAt", "-v", "ON_ERROR_STOP=1", env=db, stdin=statement).strip()


def issue(db, build):
    return run(build / "seikika", "token", "create", "--user", "dave", "--scope",
               "report:read", "--expires-in", "1h", env=db).split()[-1]


def migrate(db, build):
    issue(db, build)  # Calls PgStore::connect, including the embedded startup SQL.
    run(build / "seikika-dx", "migrate", env=db)


def catalog(db):
    # Store each definition as a readable line. Omit OIDs and wall-clock data.
    return sql(db, """
        SET search_path = pg_catalog;
        WITH rel AS (
            SELECT c.oid, n.nspname || '.' || c.relname AS name
            FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname IN ('seikika','custom') AND c.relkind IN ('r','v')
        )
        SELECT name || ' ' || a.attnum || ' ' || a.attname || ' ' ||
               format_type(a.atttypid,a.atttypmod) ||
               CASE WHEN a.attnotnull THEN ' NOT NULL' ELSE '' END ||
               CASE WHEN a.attidentity <> '' THEN ' IDENTITY ' || a.attidentity::text ELSE '' END ||
               coalesce(' DEFAULT ' || pg_get_expr(d.adbin,d.adrelid), '')
        FROM rel JOIN pg_attribute a ON a.attrelid=rel.oid
        LEFT JOIN pg_attrdef d ON d.adrelid=rel.oid AND d.adnum=a.attnum
        WHERE a.attnum>0 AND NOT a.attisdropped
        UNION ALL SELECT name || ' ' || pg_get_constraintdef(c.oid) ||
                    CASE WHEN c.convalidated THEN '' ELSE ' INVALID' END
          FROM rel JOIN pg_constraint c ON c.conrelid=rel.oid
        UNION ALL SELECT pg_get_indexdef(i.indexrelid) ||
                    CASE WHEN i.indisvalid AND i.indisready THEN '' ELSE ' INVALID' END
          FROM rel JOIN pg_index i ON i.indrelid=rel.oid
        ORDER BY 1;
    """).splitlines()


def integrity(db):
    sql(db, """
        BEGIN;
        DO $$
        BEGIN
          BEGIN
            INSERT INTO seikika.store_epoch DEFAULT VALUES;
            RAISE EXCEPTION 'accepted duplicate epoch';
          EXCEPTION WHEN unique_violation THEN NULL; END;
          BEGIN
            UPDATE seikika.store_epoch SET singleton=false;
            RAISE EXCEPTION 'accepted invalid singleton';
          EXCEPTION WHEN check_violation THEN NULL; END;
          BEGIN
            INSERT INTO seikika.raw_records VALUES ('c','k','x','{}',null,-1);
            RAISE EXCEPTION 'accepted missing input version';
          EXCEPTION WHEN foreign_key_violation THEN NULL; END;
          BEGIN
            UPDATE custom.seikika_dx_migrations SET min_reader=0;
            RAISE EXCEPTION 'accepted invalid floor';
          EXCEPTION WHEN check_violation THEN NULL; END;
        END $$;
        ROLLBACK;
    """)


def convergence(db):
    expected = json.loads((HERE / "catalog.json").read_text())
    for _ in range(3):
        migrate(db, CANDIDATE)
        actual = catalog(db)
        expect(actual == expected, f"catalog drift: {sorted(set(actual) ^ set(expected))[:5]}")
        integrity(db)


def wait_for(db, query):
    end = time.monotonic() + 5
    while time.monotonic() < end:
        value = sql(db, query)
        if value:
            return value
        time.sleep(.01)
    raise RuntimeError(f"condition never observed: {query}")


@contextmanager
def reader(db):
    lock = "BEGIN; LOCK TABLE seikika.tokens IN ACCESS SHARE MODE; SELECT pg_sleep(30)"
    pid = None
    with subprocess.Popen(["psql", "-Xq", "-c", lock], env=dict(db, PGAPPNAME="held-reader"),
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as blocker:
        try:
            pid = wait_for(db, """SELECT pid FROM pg_stat_activity
                               WHERE application_name='held-reader' AND wait_event='PgSleep'""")
            yield
        finally:
            if blocker.poll() is None:
                if pid is not None:
                    sql(db, f"SELECT pg_cancel_backend({int(pid)})")
                else:
                    blocker.terminate()


def availability(env, folder, evidence):
    from workload import p95

    limits = PROFILE["availability"]
    db = database(env, "blocked")
    sql(db, "CREATE SCHEMA custom")
    # A populated pre-scope schema. All subsequent DDL goes through the binary.
    for name in ("0001_inputs.sql", "0002_tokens.sql"):
        sql(db, (ROOT / "crates/seikika-store/migrations" / name).read_text())
    sql(db, """INSERT INTO seikika.tokens(token_hash,subject)
               SELECT i::text,'legacy' FROM generate_series(1,10000) i""")
    original = catalog(db)
    cmd = [CANDIDATE / "seikika", "token", "create", "--user", "dave"]
    with reader(db):
        with subprocess.Popen(cmd, env=db, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as proc:
            pid = wait_for(db, """SELECT pid FROM pg_stat_activity WHERE wait_event_type='Lock'
                                AND datname=current_database() AND query LIKE '%ADD COLUMN%'""")
            require(sql(db, f"SELECT pg_terminate_backend({int(pid)})") == 't', "interruption failed")
            require(proc.wait(timeout=5) != 0, "interrupted migration reported success")
        safe = catalog(db) == original

    query = folder / "traffic.sql"
    query.write_text("SELECT subject FROM seikika.tokens WHERE token_hash='1';\n")
    clients = limits["clients"]
    start = time.monotonic()
    with subprocess.Popen(["pgbench", "-n", "-l", "-c", str(clients), "-T", "4", "-f", query],
                          env=db, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as traffic:
        wait_for(db, "SELECT pid FROM pg_stat_activity WHERE application_name='pgbench' LIMIT 1")
        with reader(db):
            begin = time.monotonic()
            result = subprocess.run(cmd, env=db, capture_output=True, timeout=6)
            wait_ms = (time.monotonic() - begin) * 1000
            require(result.returncode != 0 and b"lock timeout" in result.stderr,
                    "expected a bounded PostgreSQL lock timeout")
        safe &= catalog(db) == original
        # Observe the commit independently, then cut the process without
        # consuming a readiness acknowledgement. Retry on the same state.
        with subprocess.Popen([CANDIDATE / "seikika", "serve", PORTAL, "--listen", "127.0.0.1:0"],
                              env=db, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as starter:
            try:
                wait_for(db, "SELECT to_regclass('seikika.store_epoch')")
                epoch = sql(db, "SELECT epoch FROM seikika.store_epoch")
                require(starter.poll() is None and epoch, "startup was not interrupted after commit")
            finally:
                starter.kill()
        with ThreadPoolExecutor(2) as pool:
            list(pool.map(lambda _: migrate(db, CANDIDATE), range(2)))
        elapsed = (time.monotonic() - start) * 1000
        summary, errors = traffic.communicate(timeout=10)
        (folder / "traffic.txt").write_bytes(summary + errors)
    samples = [int(line.split()[2]) / 1000 for path in folder.glob("pgbench_log.*")
               for line in path.read_text().splitlines()]
    require(samples and b"number of failed transactions:" in summary, "missing client evidence")
    failures = int(summary.split(b"number of failed transactions:")[1].split()[0])
    safe &= epoch == sql(db, "SELECT epoch FROM seikika.store_epoch")
    safe &= sql(db, "SELECT count(*) FROM seikika.tokens WHERE subject='legacy' AND scope IS NULL") == "10000"
    safe &= sql(db, "SELECT count(*) FROM custom.seikika_dx_migrations") == "1"
    safe &= catalog(db) == json.loads((HERE / "catalog.json").read_text())
    evidence.update(lock_ms=wait_ms, completion_ms=elapsed, p95_ms=p95(samples),
                    errors=failures + int(traffic.returncode != 0), samples=len(samples))
    breaches = sum(evidence[key[4:]] > limit for key, limit in limits.items() if key.startswith("max_"))
    return dict(budget_breaches=breaches, retry_safe=safe)
