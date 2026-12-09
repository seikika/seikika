#!/usr/bin/env python3
"""Measure PostgreSQL capacity directly on Seikika's migrated catalog schema."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import platform
import re
import resource
import shutil
import subprocess
import tempfile
import time
from datetime import UTC, datetime
from pathlib import Path

from catalog_load import HERE, ROOT, distinct_ports, output, save, text_file

MIGRATIONS = ROOT / "crates" / "seikika-store" / "migrations"
# Match PgStore::snapshot's raw-record projection and ordering. COPY drains every row
# across the PostgreSQL connection without building a catalog report or retaining rows.
SNAPSHOT = r"""
BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;
SELECT max(version) FROM seikika.input_versions;
COPY (
    SELECT connector, kind, external_id, data,
           to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
    FROM seikika.raw_records ORDER BY connector, kind, external_id
) TO STDOUT (FORMAT binary);
SELECT DISTINCT ON (entity_id, field) entity_id, field, value, revision, author, reason, at::text
FROM seikika.native_values ORDER BY entity_id, field, revision DESC;
COMMIT;
"""
# pgbench treats a colon followed by a variable name as a substitution even in a SQL string.
POINT = r"""
\set row random(0, :rows - 1)
SELECT data FROM seikika.raw_records
 WHERE connector = 'load' AND kind = 'service'
   AND external_id = concat('service', chr(58), 'primary-', lpad(:row::text, greatest(8, length(:row::text)), '0'));
"""
REWRITE = r"""
\set row random(0, :rows - 1)
UPDATE seikika.raw_records
 SET data = jsonb_set(data, '{enabled}', to_jsonb(NOT (data->>'enabled')::boolean)),
     observed_at = statement_timestamp()
 WHERE connector = 'load' AND kind = 'service'
   AND external_id = concat('service', chr(58), 'primary-', lpad(:row::text, greatest(8, length(:row::text)), '0'));
"""
JSONB_WIDTH = """
SELECT pg_column_size(jsonb_object_agg('field' || lpad(f::text, 4, '0'),
                                      repeat('x', :field_bytes)))
FROM generate_series(0, 255) AS fields(f);
"""
STATS = """
SELECT json_build_object(
    'main_bytes', pg_relation_size('seikika.raw_records'),
    'total_bytes', pg_total_relation_size('seikika.raw_records'),
    'database_bytes', pg_database_size(current_database()),
    'shared_blocks_read', blks_read, 'shared_blocks_hit', blks_hit,
    'temp_bytes', temp_bytes, 'deadlocks', deadlocks,
    'wal_bytes', wal_bytes)
FROM pg_stat_database CROSS JOIN pg_stat_wal WHERE datname = current_database();
"""


def command(args, **kwargs):
    return subprocess.run(args, check=True, text=True, **kwargs).stdout


def cpu_time():
    child = resource.getrusage(resource.RUSAGE_CHILDREN)
    stat = text_file("/sys/fs/cgroup/cpu.stat") or ""
    usage = re.search(r"^usage_usec (\d+)$", stat, re.MULTILINE)
    return child.ru_utime + child.ru_stime, int(usage[1]) / 1_000_000 if usage else None


class Cluster:
    def __init__(self, args, data):
        self.args, self.data = args, data
        self.port = distinct_ports(1)[0]
        self.url = f"postgresql://postgres@127.0.0.1:{self.port}/postgres"

    def tool(self, name, *args):
        return [self.args.pgbin / name, *args]

    def psql(self, *args):
        return self.tool("psql", "-XAtq", "-v", "ON_ERROR_STOP=1", self.url, *args)

    def start(self, migrations):
        command(self.tool("initdb", "-A", "trust", "-U", "postgres", "--no-locale", "-E", "UTF8",
                          "-D", self.data), stdout=subprocess.DEVNULL)
        command(self.tool("pg_ctl", "-D", self.data, "-w", "-l", self.args.out / "postgres.log",
                          "-o", f"-p {self.port} -c listen_addresses=127.0.0.1 -c unix_socket_directories=''",
                          "start"), stdout=subprocess.DEVNULL)
        for migration in migrations:
            command(self.psql("-f", migration), stdout=subprocess.DEVNULL)

    def stop(self):
        if (self.data / "postmaster.pid").exists():
            command(self.tool("pg_ctl", "-D", self.data, "-m", "fast", "-w", "stop"),
                    stdout=subprocess.DEVNULL)

    def sql(self, query):
        return command(self.psql("-c", query), stdout=subprocess.PIPE).strip()

    def seed(self, previous, rows):
        start = time.monotonic()
        for first in range(previous, rows, 16384):
            command(self.psql("-v", f"first_row={first}", "-v", f"last_row={min(rows, first + 16384)}",
                              "-v", f"seed={self.args.seed}", "-v", f"fields={self.args.fields}",
                              "-f", HERE / "postgres_seed.sql"), stdout=subprocess.DEVNULL)
        command(self.psql("-c", "ANALYZE seikika.raw_records"), stdout=subprocess.DEVNULL)
        count, versions = self.sql("""
            SELECT (SELECT count(*) FROM seikika.raw_records),
                   (SELECT sum(records) FROM seikika.input_versions);
        """).split("|")
        if int(count) != rows or int(versions) != rows:
            raise RuntimeError(f"expected {rows} records, PostgreSQL counted {count} rows and {versions} version entries")
        return time.monotonic() - start

    def snapshot(self, script):
        before = time.monotonic()
        with subprocess.Popen(self.psql("-f", script), stdout=subprocess.PIPE) as proc:
            transferred = sum(len(chunk) for chunk in iter(lambda: proc.stdout.read(1024 * 1024), b""))
            if proc.wait():
                raise RuntimeError(f"PostgreSQL snapshot stream exited with status {proc.returncode}")
        return {"seconds": time.monotonic() - before, "wire_output_bytes": transferred}

    def bench(self, rows, clients, script, directory):
        log_prefix = directory / f"{script.stem}-{clients}"
        command_args = self.tool("pgbench", "-n", "-M", "prepared", "-c", str(clients),
                                 "-j", str(min(clients, self.args.jobs)), "-T", str(self.args.seconds),
                                 "-D", f"rows={rows}", "-f", script, "--random-seed", str(self.args.seed),
                                 "-l", "--log-prefix", log_prefix, self.url)
        client_before, cgroup_before = cpu_time()
        start = time.monotonic()
        proc = subprocess.run(command_args, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        wall_seconds = time.monotonic() - start
        client_after, cgroup_after = cpu_time()
        log_prefix.with_suffix(".txt").write_text(proc.stdout, encoding="utf-8")
        # Count exact microseconds in native pgbench logs without retaining every transaction.
        histogram = {}
        for log in directory.glob(log_prefix.name + ".*"):
            if log.suffix == ".txt":
                continue
            with log.open(encoding="utf-8") as lines:
                for line in lines:
                    latency = line.split()[2]
                    if latency.isdecimal():
                        micros = int(latency)
                        histogram[micros] = histogram.get(micros, 0) + 1
        transactions = sum(histogram.values())
        reported = re.search(r"^number of transactions actually processed: (\d+)", proc.stdout, re.MULTILINE)
        if proc.returncode or not transactions or not reported or int(reported[1]) != transactions:
            raise RuntimeError(f"pgbench {script.stem} at {clients} clients failed or logs were incomplete, "
                               f"see {log_prefix.name}.txt")
        percentiles = {}
        cumulative = 0
        for latency, count in sorted(histogram.items()):
            cumulative += count
            for percentile in (50, 95, 99):
                if percentile not in percentiles and cumulative >= math.ceil(transactions * percentile / 100):
                    percentiles[percentile] = latency / 1000
        # pgbench excludes the initial connection from this TPS calculation.
        tps = next(float(line.split()[2]) for line in proc.stdout.splitlines() if line.startswith("tps = "))
        if "number of failed transactions: 0 " not in proc.stdout:
            raise RuntimeError(f"pgbench reported failed transactions, see {log_prefix.name}.txt")
        return {"workload": script.stem, "clients": clients, "transactions": transactions, "tps": tps,
                "p50_ms": percentiles[50], "p95_ms": percentiles[95], "p99_ms": percentiles[99],
                "wall_seconds": wall_seconds, "pgbench_cpu_seconds": client_after - client_before,
                "cgroup_cpu_seconds": cgroup_after - cgroup_before if None not in (cgroup_after, cgroup_before)
                else None}


def parse_list(value):
    try:
        numbers = [int(part) for part in value.split(",")]
    except ValueError as error:
        raise argparse.ArgumentTypeError("expected comma-separated integers") from error
    if not numbers or numbers[0] <= 0 or sorted(set(numbers)) != numbers:
        raise argparse.ArgumentTypeError("values must be positive and strictly increasing")
    return numbers


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path, help="new artifact directory")
    parser.add_argument("--tiers", type=parse_list, help="cumulative Service rows per stage")
    parser.add_argument("--jsonb-boundary", action="store_true", help="probe the native size limit of a 256-field JSONB object")
    parser.add_argument("--clients", default=[1, 4, 16, 32], type=parse_list)
    parser.add_argument("--jobs", type=int, default=4, help="maximum pgbench load-generator threads")
    parser.add_argument("--seconds", type=int, default=10, help="duration per pgbench window")
    parser.add_argument("--fields", type=int, default=256, help="extra fields per Service record")
    parser.add_argument("--seed", type=int, default=20261208)
    parser.add_argument("--snapshot-runs", type=int, default=2)
    parser.add_argument("--pgbin", type=Path, default=os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
    parser.add_argument("--data-dir", type=Path, help="parent for the disposable cluster, defaults to system temp")
    args = parser.parse_args()
    if not args.tiers and not args.jsonb_boundary:
        parser.error("provide --tiers, --jsonb-boundary, or both")
    if min(args.jobs, args.seconds, args.snapshot_runs) < 1 or args.fields < 0 or args.seed < 0:
        parser.error("jobs, seconds and snapshot runs must be positive. Fields and seed must be nonnegative.")
    if os.geteuid() == 0:
        parser.error("run from an unprivileged account so PostgreSQL can start its disposable cluster")
    args.out = args.out.resolve()
    args.pgbin = args.pgbin.resolve()
    return args


def jsonb_boundary(args, result, cluster):
    script = args.out / "jsonb-width.sql"
    script.write_text(JSONB_WIDTH, encoding="utf-8")
    evidence = {"fields": 256, "attempts": []}
    result["jsonb_boundary"] = evidence

    def probe(field_bytes):
        proc = subprocess.run(cluster.psql("-v", "VERBOSITY=verbose", "-v", f"field_bytes={field_bytes}",
                                           "-f", script), text=True, capture_output=True)
        attempt = {"bytes_per_field": field_bytes, "string_payload_bytes": field_bytes * 256}
        evidence["attempts"].append(attempt)
        if proc.returncode == 0:
            attempt["jsonb_bytes"] = int(proc.stdout.strip())
            return True
        attempt["stderr"] = proc.stderr.strip()
        if "54000:" not in proc.stderr or "size of jsonb object elements" not in proc.stderr:
            raise RuntimeError(f"JSONB probe did not reach the PostgreSQL object size limit: {proc.stderr.strip()}")
        return False

    # The PostgreSQL 16 JEntry offset budget is 28 bits. Find the exact uniform
    # value width for this object shape, including the field-name overhead.
    lower, upper = 1024 * 1024 - 64, 1024 * 1024
    if not probe(lower) or probe(upper):
        raise RuntimeError("the PostgreSQL JSONB format did not have the expected boundary in this bracket")
    while upper - lower > 1:
        middle = (lower + upper) // 2
        if probe(middle):
            lower = middle
        else:
            upper = middle
    evidence.update(max_bytes_per_field=lower, first_rejected_bytes_per_field=upper)
    print(f"JSONB object with 256 equal strings: {lower:,} bytes/field accepted, {upper:,} rejected", flush=True)


def measure(args, result, cluster, migrations):
    cluster.start(migrations)
    result["settings"] = {
        key: cluster.sql(f"SHOW {key}") for key in (
            "shared_buffers", "work_mem", "jit", "max_connections", "fsync", "synchronous_commit",
            "full_page_writes", "max_wal_size", "checkpoint_timeout", "autovacuum",
            "statement_timeout", "lock_timeout", "temp_file_limit",
        )
    }
    previous = 0
    for rows in args.tiers or []:
        stage = {"rows": rows, "status": "running", "pgbench": []}
        result["stages"].append(stage)
        directory = args.out / str(rows)
        directory.mkdir()
        save(args.out, result)
        print(f"{rows:,} rows with {args.fields} extra fields", flush=True)
        stage["seed_seconds"] = cluster.seed(previous, rows)
        stage["storage_before"] = json.loads(cluster.sql(STATS))
        stage["snapshot"] = [cluster.snapshot(args.out / "snapshot.sql") for _ in range(args.snapshot_runs)]
        print(f"  snapshot seconds {[round(s['seconds'], 2) for s in stage['snapshot']]}", flush=True)
        save(args.out, result)
        for workload in ("point", "rewrite"):
            for clients in args.clients:
                sample = cluster.bench(rows, clients, args.out / (workload + ".sql"), directory)
                stage["pgbench"].append(sample)
                print(f"  {workload:7} {clients:3} clients {sample['tps']:10,.0f} TPS, "
                      f"p95 {sample['p95_ms']:.2f} ms", flush=True)
                save(args.out, result)
        stage["storage_after"] = json.loads(cluster.sql(STATS))
        stage["status"] = "complete"
        save(args.out, result)
        previous = rows
    if args.jsonb_boundary:
        jsonb_boundary(args, result, cluster)


def main():
    args = arguments()
    migrations = sorted(MIGRATIONS.glob("*.sql"))
    if not migrations:
        raise RuntimeError("no Seikika migrations found")
    args.out.mkdir(parents=True)
    for name, sql in (("snapshot", SNAPSHOT), ("point", POINT), ("rewrite", REWRITE)):
        (args.out / (name + ".sql")).write_text(sql, encoding="utf-8")
    shutil.copyfile(HERE / "postgres_seed.sql", args.out / "seed.sql")
    result = {
        "schema": 1, "started_at": datetime.now(UTC).isoformat(), "platform": platform.platform(),
        "commit": output("git", "-C", ROOT, "rev-parse", "HEAD"),
        "postgres": output(args.pgbin / "postgres", "--version"),
        "pgbench": output(args.pgbin / "pgbench", "--version"),
        "cpu_quota": text_file("/sys/fs/cgroup/cpu.max"), "memory_limit": text_file("/sys/fs/cgroup/memory.max"),
        "data_parent_available_bytes": shutil.disk_usage(args.data_dir or tempfile.gettempdir()).free,
        "migrations": {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in migrations},
        "workload": {key: getattr(args, key) for key in
                     ("fields", "tiers", "clients", "jobs", "seconds", "seed", "snapshot_runs", "jsonb_boundary")},
        "stages": [],
    }
    save(args.out, result)
    try:
        with tempfile.TemporaryDirectory(prefix="seikika-postgres-", dir=args.data_dir) as work:
            cluster = Cluster(args, Path(work) / "pg")
            try:
                measure(args, result, cluster, migrations)
            finally:
                cluster.stop()
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        if result["stages"] and result["stages"][-1]["status"] == "running":
            result["stages"][-1]["status"] = "error"
        result["error"] = str(error)
        print(result["error"], flush=True)
    finally:
        save(args.out, result)
    print(f"Results in {args.out / 'results.json'}")
    return int("error" in result)


if __name__ == "__main__":
    raise SystemExit(main())
