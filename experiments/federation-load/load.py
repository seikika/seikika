#!/usr/bin/env python3
"""Federation under load: the bars in README.md, measured against a running federation.

Builds the six-portal company of examples/federated-storage with the acceptance harness
(scripts/federation-storage-acceptance.py), then drives it with oha and with Python clients for
the bars oha can't express (writes during reads, freshness lag, an outage). Prints one line per
bar with PASS or FAIL and writes every measurement to --out.
"""

import argparse
import calendar
import importlib.util
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ.setdefault("SEIKIKA_BIN", str(ROOT / "target" / "release" / "seikika"))
_spec = importlib.util.spec_from_file_location("acceptance", ROOT / "scripts" / "federation-storage-acceptance.py")
acc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(acc)
acc.PORTS["herd"] = 18086

OHA = os.environ.get("OHA", "oha")
RESULTS = {}


def url(portal, query="partial=true"):
    return f"http://127.0.0.1:{acc.PORTS[portal]}/v1/views/report?{query}"


def oha(target, token, seconds=10, connections=16, headers=()):
    """Run oha against one URL; returns throughput, latency percentiles (ms) and status counts."""
    cmd = [OHA, "-z", f"{seconds}s", "-w", "-c", str(connections), "--no-tui", "--output-format", "json",
           "-H", f"Authorization: Bearer {token}"]
    for h in headers:
        cmd += ["-H", h]
    out = json.loads(subprocess.run([*cmd, target], check=True, capture_output=True, text=True).stdout)
    pct = out.get("latencyPercentiles", {})
    return {
        "rps": round(out["summary"]["requestsPerSec"], 1),
        "p50": round((pct.get("p50") or 0) * 1000, 2),
        "p95": round((pct.get("p95") or 0) * 1000, 2),
        "p99": round((pct.get("p99") or 0) * 1000, 2),
        "statuses": out.get("statusCodeDistribution", {}),
        "errors": out.get("errorDistribution", {}),
    }


def etag(portal, token):
    _, headers, _ = acc.http("GET", url(portal), token, timeout=60)
    return {k.lower(): v for k, v in headers.items()}.get("etag")


def bar(name, passed, measured, detail=""):
    RESULTS[name] = {"pass": bool(passed), "measured": measured, "detail": detail}
    print(f"{'PASS' if passed else 'FAIL'}  {name}: {detail}", flush=True)


def cpu_seconds(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def rss_mb(pid):
    return int(Path(f"/proc/{pid}/status").read_text().split("VmRSS:")[1].split()[0]) / 1024


def clean(r):
    return not r["errors"] and set(r["statuses"]) <= {"200", "304"}


# --- bars ----------------------------------------------------------------------------------------

def b1(w):
    r = oha(url("payments"), w.tokens["alice"])
    RESULTS["_b1_p95"] = r["p95"]
    bar("B1", r["p95"] <= 50 and clean(r), r, f"payments p95 {r['p95']} ms at {r['rps']} req/s; {r['statuses']}")


def b2(w):
    tag = etag("company", w.tokens["cto"])
    r = oha(url("company"), w.tokens["cto"], headers=[f"If-None-Match: {tag}"])
    ok = r["p95"] <= 10 and set(r["statuses"]) == {"304"} and not r["errors"]
    bar("B2", ok, r, f"company 304 p95 {r['p95']} ms at {r['rps']} req/s; {r['statuses']}")


def fleet(w):
    """A parent of 60 path children of 400 services each, as the acceptance fan-out builds it."""
    if "fleet" in w.procs:
        return
    root = w.fed / "fleet"
    root.mkdir(exist_ok=True)
    base = json.loads(w.offline_report("platform"))
    sources = {}
    for i in range(60):
        (root / f"c{i}.json").write_text(json.dumps(acc.synthetic(base, f"child-{i}", 400)))
        sources[f"c{i}"] = {"title": f"Child {i}", "path": f"c{i}.json"}
    shutil.copy(w.fed / "company" / "fixtures" / "idp.ndjson", root / "idp.ndjson")
    company = (w.fed / "company" / "seikika.yaml").read_text()
    head = company.split("federation:")[0].replace("name: company", "name: fleet")
    authz = company.split("authz:")[1].replace("portal:company", "portal:fleet")
    (root / "seikika.yaml").write_text(head + "federation:\n  reportSources: " + json.dumps(sources) +
                                       "\nauthz:" + authz)
    w.serve("fleet", {"SEIKIKA_PATS": w.pats("cto")})
    acc.wait(lambda: sum(1 for c in acc.report("fleet", w.tokens["cto"])[0]["children"] if c.get("report")) == 60,
             120, what="sixty children")


def b3(w):
    fleet(w)
    size = len(acc.http("GET", url("fleet"), w.tokens["cto"], timeout=60)[2])
    r = oha(url("fleet"), w.tokens["cto"], connections=4)
    r["bytes"] = size
    bar("B3", r["p95"] <= 250 and clean(r), r,
        f"{size / 1e6:.1f} MB report, p95 {r['p95']} ms at {r['rps']} req/s, RSS {rss_mb(w.procs['fleet'].pid):.0f} MB")


def b4(w):
    fleet(w)
    tag = etag("fleet", w.tokens["cto"])
    r = oha(url("fleet"), w.tokens["cto"], headers=[f"If-None-Match: {tag}"])
    ok = r["p95"] <= 10 and set(r["statuses"]) == {"304"} and not r["errors"]
    bar("B4", ok, r, f"wide parent 304 p95 {r['p95']} ms at {r['rps']} req/s; {r['statuses']}")


class Writer(threading.Thread):
    """A connector writing `rate` one-record batches a second to payments until stopped: a new
    record each time, or, with `distinct`, the same `distinct` records over and over."""

    def __init__(self, w, rate, prefix, distinct=None):
        super().__init__(daemon=True)
        self.w, self.rate, self.prefix, self.distinct = w, rate, prefix, distinct
        self.stop, self.sent, self.failed = threading.Event(), 0, 0

    def run(self):
        start = time.monotonic()
        while not self.stop.is_set():
            try:
                n = self.sent % self.distinct if self.distinct else self.sent
                self.w.ingest("payments", "gitlab", [self.w.project(f"{self.prefix}/{n}", "payments", 50 + self.sent % 50)])
                self.sent += 1
            except (AssertionError, OSError):
                self.failed += 1
            ahead = start + (self.sent + self.failed) / self.rate - time.monotonic()
            if ahead > 0:
                time.sleep(ahead)


def b5(w):
    writer = Writer(w, 20, "load/b5")
    writer.start()
    r = oha(url("payments"), w.tokens["alice"])
    writer.stop.set()
    writer.join()
    r["writes"], r["writeFailures"] = writer.sent, writer.failed
    limit = 2 * max(RESULTS.get("_b1_p95", 0), 1)
    bar("B5", r["p95"] <= limit and clean(r) and not writer.failed, r,
        f"payments p95 {r['p95']} ms (bar {limit:.1f}) with {writer.sent / 10:.0f} writes/s, {writer.failed} failed")


def b6(w):
    background = subprocess.Popen([OHA, "-z", "60s", "-c", "8", "--no-tui", "--output-format", "json",
                                   "-H", f"Authorization: Bearer {w.tokens['cto']}", url("company")],
                                  stdout=subprocess.DEVNULL)
    lags = []
    try:
        for i in range(10):
            sid = f"service:load/b6-{i}"
            t = time.monotonic()
            w.ingest("payments", "gitlab", [w.project(f"load/b6-{i}", "payments", 90)])
            acc.wait(lambda: sid in acc.nested_services(acc.child(acc.child(
                acc.report("company", w.tokens["cto"])[0], "division")["report"], "payments")),
                30, 0.05, what=f"{sid} at the company")
            lags.append(time.monotonic() - t)
    finally:
        background.terminate()
        background.wait()
    # As registered: with 10 lags this nearest-rank "p95" is the second largest; the lags
    # themselves are in the results, and RESULTS.md gives the largest too.
    p95 = sorted(lags)[int(0.95 * (len(lags) - 1))]
    bar("B6", p95 <= 6, {"lags": [round(x, 2) for x in lags], "p95": round(p95, 2)},
        f"payments to company: median {statistics.median(lags):.2f} s, p95 {p95:.2f} s")


def b7(w):
    root = w.fed / "herd"
    root.mkdir(exist_ok=True)
    sources = {f"p{i}": {"title": f"Payments {i}", "url": f"http://127.0.0.1:{acc.PORTS['payments']}",
                         "token": "PAYMENTS_READ_TOKEN", "audience": "members", "refresh": "1s",
                         "maxStaleness": "10s"} for i in range(100)}
    shutil.copy(w.fed / "company" / "fixtures" / "idp.ndjson", root / "idp.ndjson")
    company = (w.fed / "company" / "seikika.yaml").read_text()
    head = company.split("federation:")[0].replace("name: company", "name: herd")
    authz = company.split("authz:")[1].replace("portal:company", "portal:herd")
    (root / "seikika.yaml").write_text(head + "federation:\n  reportSources: " + json.dumps(sources) +
                                       "\nauthz:" + authz)
    w.serve("herd", {"SEIKIKA_PATS": w.pats("cto"), "PAYMENTS_READ_TOKEN": w.tokens["division-reader"]})
    acc.wait(lambda: sum(1 for c in acc.report("herd", w.tokens["cto"])[0]["children"] if c.get("report")) == 100,
             60, what="a hundred sources")
    pid = w.procs["herd"].pid
    cpu0, t0 = cpu_seconds(pid), time.monotonic()
    r = oha(url("payments"), w.tokens["alice"])
    cores = (cpu_seconds(pid) - cpu0) / (time.monotonic() - t0)
    children = acc.report("herd", w.tokens["cto"])[0]["children"]
    fresh = sum(1 for c in children if c.get("source", {}).get("status") == "fresh")
    # Diagnostic: a source is stale when its data is older than maxStaleness even if every read
    # succeeded, so count the stale ones that read without error, and say how old the data is.
    clean_stale = sum(1 for c in children if c["source"].get("status") == "stale" and not c["source"].get("error"))
    as_of = min((c["source"].get("asOf") for c in children if c["source"].get("asOf")), default=None)
    age = round(time.time() - calendar.timegm(time.strptime(as_of, "%Y-%m-%dT%H:%M:%SZ"))) if as_of else None
    r.update(parentCores=round(cores, 3), fresh=fresh, staleWithoutError=clean_stale, dataAgeSeconds=age)
    w.stop("herd")
    bar("B7", r["p95"] <= 50 and fresh == 100 and cores <= 0.5 and clean(r), r,
        f"payments p95 {r['p95']} ms under the herd; {fresh}/100 fresh; parent {cores:.2f} cores")


def b8_b9(w):
    log, lock, stop = [], threading.Lock(), threading.Event()

    def client():
        while not stop.is_set():
            t = time.monotonic()
            try:
                status, headers, _ = acc.http("GET", url("payments"), w.tokens["alice"], timeout=15)
                retry = {k.lower(): v for k, v in headers.items()}.get("retry-after")
            except OSError as e:
                status, retry = f"error {type(e).__name__}", None
            with lock:
                log.append((t, time.monotonic() - t, status, retry))

    threads = [threading.Thread(target=client, daemon=True) for _ in range(8)]
    for th in threads:
        th.start()
    time.sleep(3)
    down = time.monotonic()
    w.pg("stop")
    time.sleep(7)
    up = time.monotonic()
    try:
        w.pg("start")
        up = time.monotonic()
        time.sleep(10)
    finally:
        stop.set()
        for th in threads:
            th.join(20)
    during = [e for e in log if down <= e[0] < up]
    slowest = max((e[1] for e in during), default=0)
    statuses = sorted({str(e[2]) for e in during})
    unhealthy = [e for e in during if e[2] != 200]
    ok_b8 = slowest <= 3 and all(e[2] == 503 and e[3] for e in unhealthy) and unhealthy
    first_ok = min((e[0] + e[1] for e in log if e[0] >= up and e[2] == 200), default=None)
    recovery = None if first_ok is None else first_ok - up
    bar("B8", ok_b8, {"slowest": round(slowest, 2), "statuses": statuses, "answers": len(during)},
        f"slowest answer while Postgres was down {slowest:.2f} s; statuses {statuses}")
    bar("B9", recovery is not None and recovery <= 5, {"recovery": recovery and round(recovery, 2)},
        f"first 200 {recovery:.2f} s after Postgres started" if recovery is not None else "no 200 after restart")


def b10(w, seconds, distinct=None):
    pids = {name: p.pid for name, p in w.procs.items()}
    before = {name: rss_mb(pid) for name, pid in pids.items()}
    writer = Writer(w, 5, "load/b10" + ("-fixed" if distinct else ""), distinct)
    writer.start()
    # Diagnostic only (the bar is the before/after growth): RSS every 10 s, to tell a warm-up
    # that levels off from growth that keeps going.
    samples, sampling = [], threading.Event()

    def sample():
        start = time.monotonic()
        while not sampling.wait(10):
            samples.append({"t": round(time.monotonic() - start), **{n: round(rss_mb(p)) for n, p in pids.items()}})

    sampler = threading.Thread(target=sample, daemon=True)
    sampler.start()
    try:
        oha(url("company"), w.tokens["cto"], seconds=seconds, connections=8)
    finally:
        writer.stop.set()
        writer.join()
        sampling.set()
        sampler.join()
    after = {name: rss_mb(pid) for name, pid in pids.items()}
    growth = {name: round((after[name] - before[name]) / before[name] * 100, 1) for name in pids}
    half = [s for s in samples if s["t"] >= seconds / 2]
    late = {n: round((half[-1][n] - half[0][n]) / half[0][n] * 100, 1) for n in pids} if len(half) > 1 else {}
    measured = {"before": before, "after": after, "growthPercent": growth, "secondHalfGrowthPercent": late,
                "samples": samples}
    detail = f"RSS growth over {seconds} s: {growth}; over the second half: {late}"
    if distinct:
        # Not a bar: the same mixed load, but the writer rewrites `distinct` records, so the data
        # stops growing and what RSS still gains is the server's own.
        RESULTS["B10-fixed-records"] = {"diagnostic": True, "measured": measured, "detail": detail}
        print(f"DIAG  B10 with {distinct} records rewritten: {detail}", flush=True)
    else:
        bar("B10", max(growth.values()) <= 15, measured, detail)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, help="write every measurement as JSON")
    parser.add_argument("--soak", type=int, default=0, help="seconds of mixed load for B10 (0 skips it)")
    parser.add_argument("--soak-fixed", type=int, default=0,
                        help="seconds of a diagnostic soak whose writer rewrites 20 records (not a bar)")
    parser.add_argument("--only", help="comma-separated bars, e.g. B1,B3")
    parser.add_argument("--keep", action="store_true", help="keep the work directory")
    args = parser.parse_args()
    if not shutil.which(OHA):
        sys.exit(f"{OHA} not found: cargo install --locked oha --version 1.14.0, or set OHA")
    if not os.environ.get("SEIKIKA_OPENFGA_BIN"):
        sys.exit("set SEIKIKA_OPENFGA_BIN to the openfga binary (scripts/ci-tools.sh installs it)")
    wanted = set((args.only or "B1,B2,B3,B4,B5,B6,B7,B8,B9,B10").split(","))
    work = Path(tempfile.mkdtemp(prefix="seikika-fed-load-"))
    world = acc.World(work, args.keep)
    try:
        world.setup()
        steps = [("B1", b1), ("B2", b2), ("B3", b3), ("B4", b4), ("B5", b5), ("B6", b6), ("B7", b7)]
        for name, fn in steps:
            if name in wanted:
                fn(world)
        if args.soak and "B10" in wanted:
            b10(world, args.soak)
        if args.soak_fixed:
            b10(world, args.soak_fixed, distinct=20)
        if wanted & {"B8", "B9"}:
            b8_b9(world)
    finally:
        world.close()
        if not args.keep:
            shutil.rmtree(work, ignore_errors=True)
    version = subprocess.run([os.environ["SEIKIKA_BIN"], "--version"], capture_output=True, text=True).stdout.strip()
    oha_version = subprocess.run([OHA, "--version"], capture_output=True, text=True).stdout.strip()
    machine = {"cpus": os.cpu_count(), "platform": platform.platform(), "seikika": version, "oha": oha_version}
    bars = {k: v for k, v in RESULTS.items() if not k.startswith("_") and not v.get("diagnostic")}
    diagnostics = {k: v for k, v in RESULTS.items() if isinstance(v, dict) and v.get("diagnostic")}
    failed = [k for k, v in bars.items() if not v["pass"]]
    print(f"\n{len(bars) - len(failed)} of {len(bars)} bars pass; machine {machine}")
    if args.out:
        args.out.write_text(json.dumps({"machine": machine, "bars": bars, "diagnostics": diagnostics}, indent=2) + "\n")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
