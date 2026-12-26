#!/usr/bin/env python3
"""Start one arm, time it to ready and to a fully readable catalog, sample memory, then load its
read endpoints with oha. Prints one JSON object. Usage: measure.py <arm> <catalog-dir> <out.json>.

Both arms read the same catalog (gen.py), from the same Postgres 16, on the same machine, through
the same client. Each arm is started from scratch (an empty database) for every run."""
import hashlib
import json
import os
import random
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path

from gen import GROUPS

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PG = os.environ.get("BENCH_PG", "postgres://postgres@127.0.0.1:54350")
OHA = os.environ.get("OHA", "oha")
BS_APP = Path(os.environ.get("BS_APP", "/tmp/bs/prod"))
NODE_BIN = os.environ.get("NODE_BIN", "/tmp/bs/node24/bin")
SEIKIKA = os.environ.get("SEIKIKA", str(ROOT / "target/release/seikika"))
TOKEN = "bench-static-token-0123456789abcdef"
MCP_TOKEN = "bench-mcp-token-0123456789abcdef"
DURATION = os.environ.get("BENCH_DURATION", "10s")
CONCURRENCY = os.environ.get("BENCH_CONCURRENCY", "16")
LIST_TURNS = 4  # passes over the 50 owners' lists, for 200 uncached lists per run
SPREAD = 1000  # distinct components read per run, so neither arm answers from one cached entry


def get(url, headers, timeout=5):
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.status, r.read()


def wait(pred, limit=600.0, proc=None):
    """Whether `pred` came true within the limit; at once False when `proc` has exited."""
    start = time.monotonic()
    while time.monotonic() - start < limit and (proc is None or proc.poll() is None):
        try:
            if pred():
                return True
        except Exception:
            pass
        time.sleep(0.05)
    return False


def tree_rss_mb(pid):
    """Resident memory of a process and all its descendants (the arm's whole footprint)."""
    kids = {}
    for p in Path("/proc").iterdir():
        if p.name.isdigit():
            try:
                ppid = int((p / "stat").read_text().rsplit(")", 1)[1].split()[1])
                kids.setdefault(ppid, []).append(int(p.name))
            except (OSError, IndexError, ValueError):
                pass
    total, todo = 0, [pid]
    while todo:
        q = todo.pop()
        todo.extend(kids.get(q, []))
        try:
            for line in Path(f"/proc/{q}/status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    total += int(line.split()[1])
        except OSError:
            pass
    return round(total / 1024, 1)


def kill_tree(pid):
    """SIGKILL a process and its descendants (OpenFGA, Node workers): a crash, not a shutdown."""
    kids = subprocess.run(["pgrep", "-P", str(pid)], capture_output=True, text=True).stdout.split()
    for k in kids:
        kill_tree(int(k))
    try:
        os.kill(pid, 9)
    except ProcessLookupError:
        pass


def psql(sql):
    subprocess.run(["psql", PG + "/postgres", "-qAt", "-c", sql], check=True,
                   capture_output=True)


def spread(n):
    """The components and owners the reads cycle through: the same for both arms."""
    return random.Random(n).sample(range(n), min(SPREAD, n)), [f"g{g}" for g in range(GROUPS)]


def expected_owners(catalog):
    """SHA-256 over the catalog's sorted `owner/component` pairs: what each arm must serve."""
    pairs = []
    for line in (catalog / "catalog.ndjson").open():
        rec = json.loads(line)
        if rec["kind"] == "component":
            pairs.append(f"{rec['data']['owner']}/{rec['data']['name']}")
    return digest(pairs)


def digest(pairs):
    return hashlib.sha256("\n".join(sorted(pairs)).encode()).hexdigest()


def oha(reads, headers):
    """Load each read with oha, cycling through its URLs."""
    for label, urls in reads:
        listing = Path(tempfile.mkstemp(suffix=".urls")[1])
        listing.write_text("\n".join(urls) + "\n")
        cmd = [OHA, "-z", DURATION, "-c", CONCURRENCY, "--no-tui", "--output-format", "json",
               "--urls-from-file"]
        for k, v in headers.items():
            cmd += ["-H", f"{k}: {v}"]
        out = json.loads(subprocess.run(cmd + [str(listing)], check=True, capture_output=True,
                                        text=True).stdout)
        listing.unlink()
        s = out["summary"]
        pct = out["latencyPercentiles"]
        codes = out.get("statusCodeDistribution", {})
        ms = {q: None if pct.get(q) is None else round(pct[q] * 1000, 2)
              for q in ("p50", "p95", "p99")}
        # Throughput counts only 200s: a fast error is not a read.
        ok = codes.get("200", 0) / max(sum(codes.values()), 1)
        yield {"url": label, "distinct": len(urls), "rps": round(s["requestsPerSec"] * ok, 1),
               "p50ms": ms["p50"], "p95ms": ms["p95"], "p99ms": ms["p99"], "ok": ok,
               "codes": codes, "errors": out.get("errorDistribution", {})}


def once_each(urls, headers):
    """Read every URL exactly once over CONCURRENCY connections. oha draws URLs at random, which
    repeats some and skips others, so this is curl. One curl process has a ceiling of its own: the
    second pass over the same URLs (`uncached`) shows how far below it the first one is."""
    config = Path(tempfile.mkstemp(suffix=".curl")[1])
    config.write_text("".join(f'url = "{u}"\noutput = "/dev/null"\n' for u in urls))
    cmd = ["curl", "-sS", "--no-progress-meter", "--parallel", "--parallel-max", CONCURRENCY,
           "-w", "%{http_code} %{time_total}\n", "-K", str(config)]
    for k, v in headers.items():
        cmd += ["-H", f"{k}: {v}"]
    t0 = time.monotonic()
    out = subprocess.run(cmd, check=True, capture_output=True, text=True).stdout
    wall = time.monotonic() - t0
    config.unlink()
    rows = [line.split() for line in out.splitlines()]
    if len(rows) != len(urls) or any(code != "200" for code, _ in rows):
        raise SystemExit(f"once_each: {len(rows)} answers to {len(urls)} reads, not all 200")
    return [float(t) * 1000 for _, t in rows], wall


def summary(times, wall):
    q = statistics.quantiles(times, n=100, method="inclusive")
    return {"reads": len(times), "rps": round(len(times) / wall, 1), "p50ms": round(q[49], 2),
            "p95ms": round(q[94], 2), "p99ms": round(q[98], 2)}


def uncached(arm, n):
    """Reads no earlier read has answered: each component once, and each owner's list once per
    turn, after `forget`. The `repeat` passes read the same URLs again, with decisions kept."""
    owners = spread(n)[1]
    urls = {"get": [arm.reads_url(i) for i in range(n)],
            "list": [arm.list_url(g) for g in owners]}
    out, turn = {}, 0
    for label, turns in (("get", 1), ("list", LIST_TURNS)):
        passes = {"first": ([], 0.0), "repeat": ([], 0.0)}
        for _ in range(turns):
            turn += 1
            arm.forget(turn)
            for name in passes:
                times, wall = once_each(urls[label], arm.headers)
                passes[name] = (passes[name][0] + times, passes[name][1] + wall)
        out[label] = {name: summary(*p) for name, p in passes.items()}
    return out


class Seikika:
    """As deployed: token auth (a PAT), and every read authorized by the OpenFGA co-process."""
    name = "seikika"
    port = 18090
    headers = {"authorization": f"Bearer tbx_{TOKEN}"}

    def start(self, catalog, fresh=True):
        if fresh:
            psql("DROP DATABASE IF EXISTS bench_seikika")
            psql("CREATE DATABASE bench_seikika")
        env = dict(os.environ, SEIKIKA_CONNECTORS="off", RUST_LOG="warn",
                   SEIKIKA_AUTH_MODE="token", SEIKIKA_PATS=f"bench=tbx_{TOKEN}",
                   SEIKIKA_CONNECTOR_TOKENS=f"catalog=conn_{TOKEN}",
                   SEIKIKA_OPENFGA_BIN=os.environ.get("SEIKIKA_OPENFGA_BIN",
                                                      "/tmp/tools/openfga"))
        env["DATABASE_URL"] = PG + "/bench_seikika"  # as the image takes it, not on argv
        return subprocess.Popen(
            [SEIKIKA, "serve", str(HERE / "portal"), "--listen", f"127.0.0.1:{self.port}"],
            env=env, stdout=self.log, stderr=subprocess.STDOUT)

    def ready(self):
        return get(f"{self.base}/readyz", {})[0] == 200

    def ingest(self, records):
        req = urllib.request.Request(
            f"{self.base}/v1/ingest", data=records,
            headers={"authorization": f"Bearer conn_{TOKEN}"}, method="POST")
        with urllib.request.urlopen(req, timeout=600) as r:
            assert r.status in (200, 202), r.status

    def load(self, catalog):
        self.ingest((catalog / "catalog.ndjson").read_bytes())

    def snapshot(self):
        return json.loads(get(f"{self.base}/v1/snapshot", self.headers)[1])

    def forget(self, turn):
        """Empty the authorization decisions, as any catalog change does: they are kept for one
        snapshot, so retitle one system and wait for the snapshot that has it."""
        title = f"System 0, turn {turn}"
        self.ingest((json.dumps({"type": "record", "kind": "system", "externalId": "catalog:system/s0",
                                 "data": {"name": "s0", "title": title, "owner": "g0"}})
                     + "\n").encode())
        if not wait(lambda: title in get(f"{self.base}/v1/entities/system:s0",
                                         self.headers)[1].decode(), 120):
            raise SystemExit("seikika: the retitled system never became readable")

    def loaded(self, n):
        return get(f"{self.base}/v1/entities/component:c{n - 1}", self.headers)[0] == 200

    def list_url(self, owner):
        q = urllib.parse.quote(f"entity.owner=='group:{owner}'")
        return f"{self.base}/v1/entities?kind=Component&limit=100&filter={q}"

    def reads_url(self, i):
        return f"{self.base}/v1/entities/component:c{i}"

    def reads(self, n):
        ids, owners = spread(n)
        return [("get", [self.reads_url(i) for i in ids]),
                ("list", [self.list_url(g) for g in owners])]

    def owned(self, owner):
        names, url = [], self.list_url(owner)
        while url:
            page = json.loads(get(url, self.headers)[1])
            names += [e["id"].removeprefix("component:") for e in page["items"]]
            cursor = page.get("next_cursor")
            url = cursor and self.list_url(owner) + "&cursor=" + urllib.parse.quote(cursor)
        return names

    @property
    def base(self):
        return f"http://127.0.0.1:{self.port}"


class Backstage:
    name = "backstage"
    port = 7007
    headers = {"authorization": f"Bearer {TOKEN}"}

    def start(self, catalog, fresh=True):
        if fresh:
            plugins = subprocess.run(
                ["psql", PG + "/postgres", "-qAt", "-c",
                 "SELECT datname FROM pg_database WHERE datname LIKE 'backstage_plugin_%'"],
                capture_output=True, text=True).stdout.split()
            for db in ["bench_backstage"] + plugins:
                psql(f'DROP DATABASE IF EXISTS "{db}"')
        # The template's production layering, and warn-level logs like the Seikika arm's RUST_LOG.
        cfg = HERE / "backstage" / "app-config.bench.yaml"
        env = dict(os.environ, PATH=NODE_BIN + ":" + os.environ["PATH"],
                   NODE_ENV="production", LOG_LEVEL="warn",
                   BENCH_CATALOG=str(catalog / "catalog.yaml"), BENCH_TOKEN=TOKEN,
                   BENCH_MCP_TOKEN=MCP_TOKEN, APP_CONFIG_backend_baseUrl=json.dumps(self.base),
                   APP_CONFIG_backend_listen=json.dumps(f":{self.port}"))
        return subprocess.Popen(
            ["node", "packages/backend", "--config", "app-config.yaml",
             "--config", "app-config.production.yaml", "--config", str(cfg)],
            cwd=BS_APP, env=env, stdout=self.log, stderr=subprocess.STDOUT)

    def ready(self):
        return get(f"{self.base}/.backstage/health/v1/readiness", {})[0] == 200

    def load(self, catalog):
        pass  # the catalog location is in the config; the processing loop reads it

    def forget(self, turn):
        pass  # a catalog read is a database query each time: there is no decision to empty

    def loaded(self, n):
        _, body = get(f"{self.base}/api/catalog/entities/by-query?filter=kind=component&limit=1",
                      self.headers)
        return json.loads(body)["totalItems"] >= n

    def list_url(self, owner):
        # spec.owner holds the catalog's value as written (`group:g3`), not a full ref.
        return (f"{self.base}/api/catalog/entities/by-query?limit=100"
                f"&filter=kind=component,spec.owner=group:{owner}")

    def reads_url(self, i):
        return f"{self.base}/api/catalog/entities/by-name/component/default/c{i}"

    def reads(self, n):
        ids, owners = spread(n)
        return [("get", [self.reads_url(i) for i in ids]),
                ("list", [self.list_url(g) for g in owners])]

    def owned(self, owner):
        names, url = [], self.list_url(owner)
        while url:
            page = json.loads(get(url, self.headers)[1])
            names += [e["metadata"]["name"] for e in page["items"]]
            cursor = page.get("pageInfo", {}).get("nextCursor")
            url = cursor and (f"{self.base}/api/catalog/entities/by-query?limit=100"
                              f"&cursor={urllib.parse.quote(cursor)}")
        return names

    @property
    def base(self):
        return f"http://127.0.0.1:{self.port}"


def main():
    arm = {"seikika": Seikika, "backstage": Backstage}[sys.argv[1]]()
    catalog = Path(sys.argv[2])
    n = sum(1 for line in (catalog / "catalog.ndjson").open() if '"component"' in line)
    arm.log = open(Path(sys.argv[3]).with_suffix(".log"), "w")
    t0 = time.monotonic()
    proc = arm.start(catalog)
    try:
        if not wait(arm.ready, 300, proc):
            raise SystemExit(f"{arm.name}: not ready")
        ready_s = time.monotonic() - t0
        rss_idle = tree_rss_mb(proc.pid)
        arm.load(catalog)
        if not wait(lambda: arm.loaded(n), 900):
            raise SystemExit(f"{arm.name}: catalog never fully readable")
        loaded_s = time.monotonic() - t0
        time.sleep(2)
        rss_loaded = tree_rss_mb(proc.pid)
        # Equivalence gate: every owner's components, as the catalog has them, before load testing.
        owners = spread(n)[1]
        served = digest(f"{g}/{c}" for g in owners for c in arm.owned(g))
        if served != expected_owners(catalog):
            raise SystemExit(f"{arm.name}: lists do not serve the catalog's owners")
        reads = list(oha(arm.reads(n), arm.headers))
        rss_peak = tree_rss_mb(proc.pid)
        fresh = uncached(arm, n)
        # Time readiness and the terminal catalog read, then verify restored ownership.
        kill_tree(proc.pid)
        proc.wait()
        t1 = time.monotonic()
        proc = arm.start(catalog, fresh=False)
        if not wait(arm.ready, 300, proc) or not wait(lambda: arm.loaded(n), 900):
            raise SystemExit(f"{arm.name}: did not recover after kill -9")
        recovered_s = time.monotonic() - t1
        restored = digest(f"{g}/{c}" for g in owners for c in arm.owned(g))
        if restored != served:
            raise SystemExit(f"{arm.name}: catalog ownership differs after recovery")
        result = {"arm": arm.name, "components": n, "readyS": round(ready_s, 2),
                  "catalogReadableS": round(loaded_s, 2), "rssIdleMb": rss_idle,
                  "rssLoadedMb": rss_loaded, "rssAfterLoadMb": rss_peak,
                  "recoveredS": round(recovered_s, 2), "ownersDigest": served,
                  "reads": reads, "uncached": fresh}
    finally:
        kill_tree(proc.pid)
        proc.wait()
    Path(sys.argv[3]).write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
