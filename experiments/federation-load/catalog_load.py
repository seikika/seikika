#!/usr/bin/env python3
"""Find the capacity of Seikika's served federated grid on disposable PostgreSQL."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import platform
import re
import secrets
import shutil
import signal
import socket
import statistics
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from datetime import UTC, datetime
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

import catalog_fixture as fixture

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REPORT = "/v1/views/report?partial=true"
BUDGET = {"report_p95_ms": 500, "query_p95_ms": 300, "probe_p95_ms": 100,
          "grid_ready_ms": 2500, "expand_ms": 500}
RATCHET_MARGIN = 0.25
RATCHET_FLOORS = {"report_p95_ms": 50, "query_p95_ms": 10, "probe_idle_p95_ms": 10,
                  "probe_busy_p95_ms": 10, "grid_ready_ms": 250, "expand_ms": 100}
PROFILES = {
    "smoke": {"tiers": (256,), "fields": 64, "seconds": 4, "browser_runs": 1},
    "scale": {"tiers": (256, 1024, 1536, 2048, 4096, 16384, 32768), "fields": 256, "seconds": 10, "browser_runs": 3},
}
OPENER = build_opener(ProxyHandler({}))


class PublicationLimit(RuntimeError):
    """A parent rejected the publication at an explicit size limit."""


def run(args, **options):
    return subprocess.run(args, check=True, text=True, timeout=options.pop("timeout", 60), **options).stdout


def output(*command):
    return run(command, stdout=subprocess.PIPE).strip()


def request(url, token="", body=None, timeout=15):
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    if body is not None:
        headers["Content-Type"] = "application/x-ndjson"
    with OPENER.open(Request(url, data=body, headers=headers), timeout=timeout) as response:
        data = response.read()
        return json.loads(data), len(data)


def report_size(url, token):
    req = Request(url, headers={"Authorization": f"Bearer {token}"})
    with OPENER.open(req, timeout=30) as response:
        return sum(len(chunk) for chunk in iter(lambda: response.read(1024 * 1024), b""))


def wait_for(label, action, timeout, processes):
    deadline = time.monotonic() + timeout
    last = "condition has not been met"
    while time.monotonic() < deadline:
        for name, proc in processes.items():
            if proc.poll() is not None:
                raise RuntimeError(f"{name} exited with {proc.returncode}, see {name}.log")
        try:
            result = action(max(0.1, min(15, deadline - time.monotonic())))
            if result is not None:
                return result
        except (URLError, TimeoutError, ConnectionError) as error:
            if isinstance(error, HTTPError) and error.code not in (502, 503, 504):
                raise RuntimeError(f"{label}: HTTP {error.code} {error.read(500).decode(errors='replace')}") from error
            last = str(error)
        time.sleep(0.4)
    raise TimeoutError(f"{label} exceeded {timeout}s ({last})")


def text_file(path):
    try:
        return Path(path).read_text().strip()
    except OSError:
        return None


class Federation:
    def __init__(self, work, artifacts, args):
        self.work, self.artifacts, self.args = work, artifacts, args
        self.proc = {}
        self.port = {}
        self.pg_port = distinct_ports(1)[0]
        self.pg_data = work / "pg"
        self.reader, self.parent, self.writer = ("tbx_" + secrets.token_hex(24) for _ in range(3))
        self.kinds = fixture.kind_names(args.extra_kinds)

    def db(self, portal):
        return f"postgresql://postgres@127.0.0.1:{self.pg_port}/{portal}"

    def sql(self, portal, sql):
        return output(self.args.pgbin / "psql", "-XAtq", "-v", "ON_ERROR_STOP=1", self.db(portal), "-c", sql)

    def start(self):
        pg = self.args.pgbin
        run([pg / "initdb", "-A", "trust", "-U", "postgres", "--no-locale", "-E", "UTF8", "-D", self.pg_data],
            stdout=subprocess.DEVNULL)
        run([pg / "pg_ctl", "-D", self.pg_data, "-w", "-l", self.artifacts / "postgres.log",
             "-o", f"-p {self.pg_port} -c listen_addresses=127.0.0.1 -c unix_socket_directories='' "
             "-c shared_buffers=128MB -c max_connections=100 -c jit=off", "start"],
            stdout=subprocess.DEVNULL)
        # Allocate distinct addresses before writing manifests with references to their children.
        self.port = dict(zip(fixture.TOPOLOGY, distinct_ports(len(fixture.TOPOLOGY)), strict=True))
        for portal in fixture.TOPOLOGY:
            run([pg / "createdb", "--maintenance-db", self.db("postgres"), portal])
            directory = self.work / portal
            directory.mkdir()
            (directory / "seikika.yaml").write_text(json.dumps(fixture.manifest(
                portal, self.args.fields, self.kinds, self.port)), encoding="utf-8")
            (directory / "model.fga").write_text(fixture.model(self.kinds), encoding="utf-8")
            env = {key: os.environ[key] for key in ("PATH", "HOME", "LANG", "LD_LIBRARY_PATH") if key in os.environ}
            env.update(SEIKIKA_AUTH_MODE="token", SEIKIKA_OPENFGA_BIN=self.args.openfga,
                       SEIKIKA_STATE_DIR=str(self.work / "state" / portal),
                       SEIKIKA_PATS=f"reader={self.reader},parent={self.parent};scope=report:read",
                       SEIKIKA_CONNECTOR_TOKENS=f"load={self.writer}", SEIKIKA_CONNECTORS="off",
                       DATABASE_URL=self.db(portal), RUST_LOG="warn", NO_COLOR="1",
                       TOKIO_WORKER_THREADS="2", RAYON_NUM_THREADS="2", GOMAXPROCS="2")
            env.update({f"LOAD_{child.upper()}_TOKEN": self.parent for child in fixture.TOPOLOGY[portal]})
            with (self.artifacts / f"{portal}.log").open("wb") as log:
                self.proc[portal] = subprocess.Popen(
                    [self.args.binary, "serve", directory, "--listen", f"127.0.0.1:{self.port[portal]}"],
                    env=env, stdout=log, stderr=log, start_new_session=True)
            wait_for(f"{portal} readiness", lambda t: request(self.url(portal, "/readyz"), timeout=t),
                     60, self.proc)

    def close(self):
        for proc in reversed(list(self.proc.values())):
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
        for proc in self.proc.values():
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
        if (self.pg_data / "postmaster.pid").exists():
            run([self.args.pgbin / "pg_ctl", "-D", self.pg_data, "-m", "fast", "-w", "stop"],
                stdout=subprocess.DEVNULL)

    def url(self, portal, path):
        return f"http://127.0.0.1:{self.port[portal]}{path}"

    def seed(self, previous, target):
        start = time.monotonic()
        versions = {}
        for leaf, count in fixture.allocation(target).items():
            records = fixture.records(leaf, fixture.allocation(previous)[leaf], count,
                                      self.args.fields, self.kinds, self.args.seed)
            for n, body in fixture.batches(records):
                receipt, _ = request(self.url(leaf, "/v1/ingest"), self.writer, body, timeout=30)
                if receipt["accepted"] != n:
                    raise RuntimeError(f"{leaf} ingest reported {receipt['accepted']} of {n} records")
                versions[leaf] = receipt["input_version"]
        return versions, start

    def published(self, target, versions, started, evidence):
        expected = fixture.allocation(target)
        evidence.update(snapshots={}, leaf_report_bytes={})
        for portal, version in versions.items():
            def snapshot(timeout, name=portal, minimum=version):
                snap, _ = request(self.url(name, "/v1/snapshot"), self.reader, timeout=timeout)
                return snap if snap["input_version"] >= minimum else None

            verified = wait_for(f"{portal} local snapshot", snapshot, self.args.publish_timeout, self.proc)
            evidence["snapshots"][portal] = {key: verified[key]
                                              for key in ("input_version", "recompute_ms", "entities")}
            evidence["leaf_report_bytes"][portal] = report_size(self.url(portal, REPORT), self.parent)

        def visible(timeout):
            report, size = request(self.url("root", REPORT), self.reader, timeout=timeout)
            publications = dict(walk_reports(report))
            for name, publication in publications.items():
                for child in publication.get("children", []):
                    source = child.get("source", {})
                    error = source.get("error") or child.get("error")
                    if error:
                        evidence.setdefault("source_errors", {})[f"{name}/{child['key']}"] = error
                        if "report publication exceeds" in error.lower():
                            raise PublicationLimit(f"{name}/{child['key']}: {error}")
            if publications.keys() != fixture.TOPOLOGY.keys():
                return None
            for name, publication in publications.items():
                if publication["publication"]["store"] != "postgres":
                    raise RuntimeError(f"{name} used {publication['publication']['store']}, expected postgres")
            for name, count in expected.items():
                rep = publications[name]
                if rep["publication"]["inputVersion"] < versions[name]:
                    return None
                catalog = rep.get("catalog", {})
                services = catalog.get("Service", [])
                if len(services) != count or len(catalog.get("Probe", [])) != fixture.PROBES_PER_LEAF:
                    raise RuntimeError(f"{name} published an unexpected catalog at the requested input version")
                if any(len(catalog.get(k, [])) != fixture.SIDE_ROWS_PER_KIND for k in self.kinds[2:]):
                    raise RuntimeError(f"{name} did not publish the auxiliary kinds")
                last_id = f"service:{name}-{count - 1:08}"
                first = rep["entities"][last_id]["fields"]
                reference = fixture.service_fields(name, count - 1, self.args.fields, self.args.seed)
                if any(first.get(key) != value for key, value in reference.items()):
                    raise RuntimeError(f"{name} publication lost generated field values for {last_id}")
            return size

        size = wait_for("root federation publication", visible, self.args.publish_timeout, self.proc)
        evidence.update(report_bytes=size, seed_to_root_seconds=time.monotonic() - started)

    def postgres_stats(self):
        return {name: json.loads(self.sql(name, """
            SELECT json_build_object(
              'bytes', pg_database_size(current_database()),
              'raw_records', (SELECT count(*) FROM seikika.raw_records),
              'transactions', xact_commit, 'blocks_read', blks_read, 'blocks_hit', blks_hit,
              'tuples_returned', tup_returned)
            FROM pg_stat_database WHERE datname = current_database()
        """)) for name in self.port}

    def rss(self):
        return {name: int(status.split("VmRSS:")[1].split()[0])
                for name, proc in self.proc.items()
                if (status := text_file(f"/proc/{proc.pid}/status")) and "VmRSS:" in status}


# Bind simultaneously so the kernel cannot assign the same port twice.
def distinct_ports(count):
    with ExitStack() as stack:
        listeners = [stack.enter_context(socket.socket()) for _ in range(count)]
        for sock in listeners:
            sock.bind(("127.0.0.1", 0))
        return [sock.getsockname()[1] for sock in listeners]


def walk_reports(report):
    yield report["publication"]["portal"], report
    for child in report.get("children", []):
        nested = child.get("report")
        if nested and nested.get("publication"):
            yield from walk_reports(nested)


def http_load(args, url, token, rate, seconds, raw_file):
    env = {key: val for key, val in os.environ.items() if key != "NO_COLOR"}
    try:
        raw = run([args.oha, "--no-tui", "--output-format", "json", "--latency-correction", "-w",
                   "-z", f"{seconds}s", "-c", str(args.connections), "-q", str(rate), "-t", "8s",
                   "-H", f"Authorization: Bearer {token}", url],
                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=seconds + 20, env=env)
    except subprocess.CalledProcessError as error:
        raise RuntimeError(f"oha exited with {error.returncode}: {error.stderr.strip()}") from None
    except subprocess.TimeoutExpired:
        raise TimeoutError(f"oha did not finish the {raw_file.stem} window") from None
    raw_file.write_text(raw, encoding="utf-8")
    data = json.loads(raw)
    statuses = data["statusCodeDistribution"]
    errors = data["errorDistribution"]
    return {"requested_rps": rate, "seconds": seconds, "statuses": statuses, "errors": errors,
            "p50_ms": ms(data, "p50"), "p95_ms": ms(data, "p95"), "p99_ms": ms(data, "p99"),
            "requests_per_second": data["summary"]["requestsPerSec"]}


def ms(data, key):
    value = data.get("latencyPercentiles", {}).get(key)
    return value * 1000 if value is not None else None


def read_paths(world, rows):
    limit = 50
    query = "/v1/entities?" + urlencode({"kind": "Service", "limit": limit, "fields": "region,tier,latency",
                                        "filter": "entity.latency >= 350.0 && entity.enabled"})
    probe = "/v1/entities?" + urlencode({"kind": "Probe", "limit": fixture.PROBES_PER_LEAF, "fields": "id"})
    matching_services = sum(row * 37 % 7000 >= 3500 and row % 7 != 0
                            for row in range(fixture.allocation(rows)["primary"]))
    for path, kind, count in ((query, "Service", min(limit, matching_services)),
                              (probe, "Probe", fixture.PROBES_PER_LEAF)):
        payload, _ = request(world.url("primary", path), world.reader)
        ids = [item["id"] for item in payload["items"]]
        if len(ids) != count or len(ids) != len(set(ids)) or any(not item.startswith(kind.lower() + ":") for item in ids):
            raise RuntimeError(f"{kind} query returned unexpected entities")
    return query, probe


def browser_run(args, url, rows, report_path, env):
    command = [args.node, HERE / "catalog_browser.mjs", url, str(rows), str(args.visible_fields), report_path]
    with subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as proc:
        try:
            stdout, stderr = proc.communicate(timeout=135)
        except (subprocess.TimeoutExpired, KeyboardInterrupt):
            # Give Puppeteer a chance to close Chrome and its temporary profile.
            proc.terminate()
            try:
                proc.communicate(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.communicate()
            raise
        if proc.returncode:
            raise subprocess.CalledProcessError(proc.returncode, command, stdout, stderr)
    return json.loads(stdout.splitlines()[-1])


def measure(world, rows, directory):
    args = world.args
    query, probe = read_paths(world, rows)

    def hit(name, portal, path, rate):
        return http_load(args, world.url(portal, path), world.reader, rate, args.seconds,
                         directory / f"{name}.oha.json")

    http = {"report": hit("report", "root", REPORT, args.report_rate),
            "probe_idle": hit("probe_idle", "primary", probe, args.probe_rate)}
    with ThreadPoolExecutor(max_workers=2) as pool:
        heavy = pool.submit(hit, "query", "primary", query, args.query_rate)
        http["probe_busy"] = hit("probe_busy", "primary", probe, args.probe_rate)
        http["query"] = heavy.result()

    samples, errors = [], []
    for i in range(args.browser_runs):
        env = {**os.environ, "CATALOG_LOAD_READER": world.reader, "CHROME_PATH": args.chrome,
               "LIGHTHOUSE_TOOLS": str(args.lighthouse_tools)}
        try:
            samples.append(browser_run(args, world.url("root", "/#catalog/Service?view=grid"),
                                       rows, directory / f"browser-{i + 1}", env))
        except (subprocess.TimeoutExpired, subprocess.CalledProcessError) as error:
            detail = error.stderr or str(error)
            if isinstance(detail, bytes):
                detail = detail.decode(errors="replace")
            errors.append(detail[-2500:])
    return http, {"samples": samples, "errors": errors}


def grade(stage):
    failed = []
    metrics = {}
    for key, sample in stage["http"].items():
        successes = sample["statuses"].get("200", 0)
        if sample["errors"] or set(sample["statuses"]) - {"200"}:
            failed.append(f"{key} had HTTP or transport errors")
        if successes < math.ceil(sample["requested_rps"] * sample["seconds"] * 0.9):
            failed.append(f"{key} delivered under 90% of the requested arrivals")
        metric = key if key in ("report", "query") else "probe"
        metrics[f"{key}_p95_ms"] = sample["p95_ms"]
        if sample["p95_ms"] is None or sample["p95_ms"] > BUDGET[f"{metric}_p95_ms"]:
            failed.append(f"{key} p95 exceeded {BUDGET[f'{metric}_p95_ms']} ms")
    browser = stage["browser"]
    if browser["errors"] or not browser["samples"]:
        failed.append("a browser run did not render and expand the expected grid")
    if browser["samples"]:
        metrics["grid_ready_ms"] = statistics.median(s["gridReadyMs"] for s in browser["samples"])
        metrics["expand_ms"] = statistics.median(max(s["expansionMs"]) for s in browser["samples"])
        for key in ("grid_ready_ms", "expand_ms"):
            if metrics[key] > BUDGET[key]:
                failed.append(f"{key} exceeded {BUDGET[key]} ms")
    return failed, metrics


def openfga_version(binary):
    process = subprocess.run([binary, "version"], check=True, text=True, capture_output=True, timeout=20)
    version = re.search(r"OpenFGA version `([^`]+)`", process.stdout + process.stderr)
    if not version:
        raise ValueError("Unable to identify the OpenFGA version")
    return version[1]


def metadata(args):
    cpu = text_file("/proc/cpuinfo") or ""
    machine = {"os": platform.system(), "arch": platform.machine(),
               "cpu_model": next((line.split(":", 1)[1].strip() for line in cpu.splitlines()
                                  if line.startswith("model name")), None),
               "logical_cpus": len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count(),
               "cpu_quota": text_file("/sys/fs/cgroup/cpu.max"),
               "memory_limit": text_file("/sys/fs/cgroup/memory.max"),
               "runner": args.runner,
               "postgres": output(args.pgbin / "postgres", "--version"),
               "openfga": openfga_version(args.openfga),
               "oha": output(args.oha, "--version"), "node": output(args.node, "--version"),
               "chrome": output(args.chrome, "--version"),
               "browser_packages": {
                   key: json.loads((args.lighthouse_tools / "node_modules" / key / "package.json").read_text())["version"]
                   for key in ("lighthouse", "puppeteer-core")
               }}
    with args.binary.open("rb") as binary:
        digest = hashlib.file_digest(binary, "sha256").hexdigest()
    commit = output("git", "-C", ROOT, "rev-parse", "HEAD")
    return {"schema": 1, "started_at": datetime.now(UTC).isoformat(), "commit": commit,
            "dirty": bool(output("git", "-C", ROOT, "status", "--porcelain")),
            "binary": {"version": output(args.binary, "--version"), "sha256": digest, "build": args.build,
                       "revision": args.revision or (commit if args.uses_default_binary else None)},
            "machine": machine, "workload": {
                "profile": args.profile, "tiers": list(args.tiers), "fields": args.fields, "extra_kinds": args.extra_kinds,
                "visible_fields": args.visible_fields, "seed": args.seed, "seconds": args.seconds,
                "browser_runs": args.browser_runs, "report_rate": args.report_rate, "probe_rate": args.probe_rate,
                "query_rate": args.query_rate, "connections": args.connections,
                "publish_timeout": args.publish_timeout, "topology": {k: list(v) for k, v in fixture.TOPOLOGY.items()},
            }, "budget": BUDGET, "stages": []}


def compare(reference, current):
    keys = ("schema", "machine", "workload", "budget")
    if any(reference.get(key) != current[key] for key in keys) or reference["binary"]["build"] != current["binary"]["build"]:
        raise ValueError("Reference needs the same workload, tool versions, machine class, runner label and build profile")
    expected = {stage["service_rows"]: stage for stage in reference["stages"] if stage["status"] == "pass"}
    if not expected:
        raise ValueError("Reference must include at least one passing stage")
    candidate = {stage["service_rows"]: stage for stage in current["stages"]}
    regressions = []
    for rows, before in expected.items():
        after = candidate.get(rows, {})
        if after.get("status") != "pass":
            regressions.append(f"{rows} rows no longer pass")
            continue
        for key, previous in before["metrics"].items():
            now = after["metrics"][key]
            if now > previous + max(previous * RATCHET_MARGIN, RATCHET_FLOORS[key]):
                regressions.append(f"{rows} rows {key}: {previous:.1f} → {now:.1f} ms")
    return regressions


def save(directory, result):
    target = directory / "results.json"
    pending = target.with_suffix(".tmp")
    pending.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    pending.replace(target)


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="new directory for reports, raw data and logs")
    parser.add_argument("--profile", choices=PROFILES, default="scale")
    parser.add_argument("--tiers", help="strictly increasing Service row counts across both leaves, comma-separated")
    parser.add_argument("--fields", type=int, help="additional fields declared per Service")
    parser.add_argument("--extra-kinds", type=int, default=8)
    parser.add_argument("--visible-fields", type=int, default=5, help="extra field columns visible in the grid")
    parser.add_argument("--seed", type=int, default=20261208)
    parser.add_argument("--seconds", type=int, help="duration of each HTTP load window")
    parser.add_argument("--browser-runs", type=int, help="fresh Chromium runs per tier")
    parser.add_argument("--report-rate", type=int, default=10)
    parser.add_argument("--query-rate", type=int, default=15)
    parser.add_argument("--probe-rate", type=int, default=20)
    parser.add_argument("--connections", type=int, default=8)
    parser.add_argument("--publish-timeout", type=int, default=90, help="seconds to await each local or root publication")
    parser.add_argument("--continue-after-breach", action="store_true")
    parser.add_argument("--reference", type=Path, help="matching results.json from a pinned reference revision")
    parser.add_argument("--runner", default="local", help="label for machine and runner comparisons")
    parser.add_argument("--build", choices=("release", "debug"), default="release")
    parser.add_argument("--binary", type=Path, default=os.environ.get("SEIKIKA_BIN"))
    parser.add_argument("--revision", help="source commit for an explicitly supplied binary")
    parser.add_argument("--pgbin", type=Path, default=os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
    parser.add_argument("--openfga", default=os.environ.get("SEIKIKA_OPENFGA_BIN", "openfga"))
    parser.add_argument("--oha", default=os.environ.get("OHA", "oha"))
    parser.add_argument("--node", default="node")
    parser.add_argument("--chrome", default=os.environ.get("CHROME_PATH", shutil.which("chromium") or
                                                           shutil.which("google-chrome") or "chromium"))
    parser.add_argument("--lighthouse-tools", type=Path, default=os.environ.get("LIGHTHOUSE_TOOLS"))
    args = parser.parse_args()
    profile = PROFILES[args.profile]
    try:
        args.tiers = tuple(int(i) for i in args.tiers.split(",")) if args.tiers else profile["tiers"]
    except ValueError:
        parser.error("--tiers requires comma-separated integers")
    if not args.tiers or args.tiers[0] < 64 or tuple(sorted(set(args.tiers))) != args.tiers:
        parser.error("--tiers must increase strictly, starting at 64 or more")
    for key in ("fields", "seconds", "browser_runs"):
        if getattr(args, key) is None:
            setattr(args, key, profile[key])
    if not 0 <= args.visible_fields <= args.fields or not 0 <= args.extra_kinds:
        parser.error("field and kind counts must be nonnegative and visible fields cannot exceed declared fields")
    if min(args.seconds, args.browser_runs, args.report_rate, args.probe_rate, args.query_rate,
           args.connections, args.publish_timeout) < 1:
        parser.error("rates, times, connections and browser runs must be positive")
    if args.lighthouse_tools is None:
        parser.error("set LIGHTHOUSE_TOOLS to a directory containing Lighthouse and puppeteer-core")
    if os.geteuid() == 0:
        parser.error("run as an unprivileged user so PostgreSQL initdb can start its private cluster")
    args.uses_default_binary = args.binary is None
    args.binary = (args.binary or ROOT / "target" / args.build / "seikika").resolve()
    args.pgbin = args.pgbin.resolve()
    args.lighthouse_tools = args.lighthouse_tools.resolve()
    args.out = args.out.resolve()
    return args


def sweep(args, result, world):
    world.start()
    previous = 0
    versions = {}
    for rows in args.tiers:
        print(f"{rows:,} Service rows × {args.fields} additional fields", flush=True)
        directory = args.out / str(rows)
        directory.mkdir()
        stage = {"service_rows": rows, "service_rows_by_leaf": fixture.allocation(rows),
                 "populated_extra_values": sum(
                     (count // 10) * 8 * args.fields
                     + sum((r + f * 3) % 10 >= 2 for r in range(count % 10) for f in range(args.fields))
                     for count in fixture.allocation(rows).values()),
                 "status": "running"}
        result["stages"].append(stage)
        save(args.out, result)
        try:
            updated_versions, started = world.seed(previous, rows)
            # A narrow tier increment can leave a leaf unchanged.
            versions.update(updated_versions)
            stage["publication"] = {}
            stage["postgres_before"] = world.postgres_stats()
            world.published(rows, versions, started, stage["publication"])
            stage["seikika_rss_before_kib"] = world.rss()
            stage["http"], stage["browser"] = measure(world, rows, directory)
            stage["breaches"], stage["metrics"] = grade(stage)
            stage["status"] = "breach" if stage["breaches"] else "pass"
            stage["postgres_after"] = world.postgres_stats()
            stage["seikika_rss_after_kib"] = world.rss()
        except PublicationLimit as error:
            stage.update(status="breach", breaches=[str(error)], metrics={})
        except Exception as error:
            stage["status"] = "error"
            stage["error"] = f"{type(error).__name__}: {error}"
            raise
        finally:
            save(args.out, result)
        print(f"  {stage['status'].upper()} {json.dumps(stage['metrics'])}", flush=True)
        for reason in stage["breaches"]:
            print(f"  {reason}", flush=True)
        if stage["breaches"] and (not args.continue_after_breach or "http" not in stage):
            break
        previous = rows


def main():
    args = arguments()
    result = metadata(args)
    reference = None
    if args.reference:
        raw_reference = args.reference.read_bytes()
        reference = json.loads(raw_reference)
        result["ratchet"] = {"reference_sha256": hashlib.sha256(raw_reference).hexdigest(),
                             "relative_margin": RATCHET_MARGIN, "noise_floor_ms": RATCHET_FLOORS}
    args.out.mkdir(parents=True)
    save(args.out, result)
    try:
        with tempfile.TemporaryDirectory(prefix="seikika-catalog-") as work:
            world = Federation(Path(work), args.out, args)
            try:
                sweep(args, result, world)
            finally:
                world.close()
        if reference is not None:
            result["regressions"] = compare(reference, result)
            for regression in result["regressions"]:
                print(f"  regression: {regression}", flush=True)
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        result["error"] = f"{type(error).__name__}: {error}"
        print(result["error"], flush=True)
    finally:
        save(args.out, result)
    print(f"Results: {args.out / 'results.json'}")
    failed_smoke = args.profile == "smoke" and any(s["status"] != "pass" for s in result["stages"])
    return int(bool(result.get("error") or result.get("regressions") or failed_smoke))


if __name__ == "__main__":
    raise SystemExit(main())
