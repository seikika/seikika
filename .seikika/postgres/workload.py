"""Paired PostgreSQL 16 workload. Retain raw client samples and JSON plans."""

from hashlib import sha256
import json
import math
from statistics import median
import time

from database import PROFILE, database, migrate, require, run, sql


LIMITS = PROFILE["workload"]
POINT = """SELECT data FROM seikika.raw_records
           WHERE connector='probe' AND kind='service' AND external_id=CAST(:key AS text)"""
SNAPSHOT = """SELECT connector,kind,external_id,data,observed_at FROM seikika.raw_records
              ORDER BY connector,kind,external_id"""
REWRITE = """UPDATE seikika.raw_records SET data=jsonb_set(data,'{enabled}',
             to_jsonb(NOT (data->>'enabled')::boolean))
             WHERE connector='probe' AND kind='service' AND external_id=CAST(:key AS text)
             RETURNING data"""
QUERIES = {"snapshot": SNAPSHOT, "point": POINT, "rewrite": REWRITE}


def seed(db, rows):
    sql(db, f"""
      INSERT INTO seikika.input_versions(kind,records) VALUES ('ingest',{rows});
      INSERT INTO seikika.raw_records(connector,kind,external_id,data,version)
      SELECT 'probe','service',i::text,
        jsonb_build_object('id',i,'enabled',true,'payload',repeat(md5(i::text),16)),1
      FROM generate_series(1,{rows}) i;
      ANALYZE seikika.raw_records;
    """)


def matches(db, rows):
    # Recompute every field independently of the measured projections.
    return sql(db, f"""
      SELECT count(*)={rows} AND count(DISTINCT external_id)={rows} AND
        bool_and(connector='probe' AND kind='service' AND observed_at IS NULL AND version=1
          AND external_id::int BETWEEN 1 AND {rows}
          AND data=jsonb_build_object('id',external_id::int,'enabled',true,
                                      'payload',repeat(md5(external_id),16)))
      FROM seikika.raw_records;
    """) == "t"


def plan(db, query):
    result = sql(db, "BEGIN; EXPLAIN (ANALYZE, BUFFERS, WAL, TIMING OFF, FORMAT JSON) "
                 + query.replace(":key", "1") + "; ROLLBACK;")
    return json.loads(result)[0]


def p95(values):
    return sorted(values)[math.ceil(len(values) * .95) - 1]


def window(db, folder, name, clients, count):
    # Even numbers of complete cycles restore every changed row. Each writer
    # has its own range. Alternate hot keys with points spread over the table.
    query = QUERIES[name]
    script = folder / "run.sql"
    script.write_text(r"""\set i :i + 1
\set key 1 + :client_id + :clients * ((:i % 2) * (:span - 32) + (:i % 32))
""" + query + ";\n")
    before = sql(db, "SELECT pg_current_wal_insert_lsn()")
    start = time.monotonic()
    summary = run("pgbench", "-n", "-M", "prepared", "-l", "-c", str(clients), "-t", str(count),
                  "-D", "i=0", "-D", f"clients={clients}", "-D", f"span={LIMITS['rows']//clients}",
                  "-f", script, env=db, cwd=folder)
    elapsed = time.monotonic() - start
    wal = int(sql(db, f"SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(),'{before}')"))
    (folder / "summary.txt").write_text(summary)
    values = [int(line.split()[2]) / 1000 for path in folder.glob("pgbench_log.*")
              for line in path.read_text().splitlines()]
    require(len(values) == clients * count, f"incomplete pgbench window {folder}")
    return dict(p95_ms=p95(values), tps=len(values) / elapsed, wal_bytes_per_tx=wal / len(values))


def compare(env, builds, folder, evidence):
    rows = LIMITS["rows"]
    dbs = {}
    results_match = True
    for label, build in builds.items():
        db = dbs[label] = database(env, label)
        sql(db, "CREATE SCHEMA custom")
        migrate(db, build)
        seed(db, rows)
        results_match &= matches(db, rows)
    cells = evidence["cells"] = []
    breaches = 0
    for name, query in QUERIES.items():
        budget = LIMITS[name]
        expected_rows = rows if name == "snapshot" else 1
        for label, db in dbs.items():
            sample = plan(db, query)
            (folder / f"{label}-{name}.json").write_text(json.dumps(sample, indent=2))
            results_match &= sample["Plan"]["Actual Rows"] == expected_rows
        # Compare the ordered response and the result of a write, not just
        # the final database after an even number of toggles.
        replies = [sql(db, "BEGIN; " + query.replace(":key", "1") + "; ROLLBACK;")
                   for db in dbs.values()]
        results_match &= replies[0] == replies[1] and len(replies[0].splitlines()) == expected_rows
        if name != "snapshot":
            results_match &= json.loads(replies[0])["enabled"] == (name == "point")
        evidence[name] = sha256(replies[0].encode()).hexdigest()
        for clients in LIMITS["clients"]:
            series = {key: [] for key in dbs}
            for rep in range(LIMITS["repetitions"]):
                for label in list(dbs)[::(-1 if rep % 2 else 1)]:
                    path = folder / f"{name}-{clients}-{label}-{rep}"
                    path.mkdir()
                    series[label].append(window(dbs[label], path, name, clients, budget["transactions"]))
                    results_match &= matches(dbs[label], rows)
            observed = {key: median(r[key] for r in series["candidate"]) for key in series["candidate"][0]}
            violations = [k for k, limit in budget.items() if k != "transactions"
                          and (observed[k[4:]] > limit if k.startswith("max_") else observed[k[4:]] < limit)]
            cells.append(dict(query=name, clients=clients, samples=series, median=observed, violations=violations))
            breaches += len(violations)
    return dict(results_match=results_match, budget_breaches=breaches)
