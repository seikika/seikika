#!/usr/bin/env python3
"""Break a served portal on purpose, the ways production does, and measure what its readers and its
operator see. Each check has a bar set before its first run (README.md).

Usage: rehearse.py [--seikika BINARY] [--previous BINARY] [--components N] [--batches N]
                   [--out results.json] [CHECK…]

Needs Postgres 16 server programs, `openfga` on PATH or in SEIKIKA_OPENFGA_BIN, and Linux. It starts
its own Postgres in a temporary directory. As root, it runs Postgres as the `postgres` user."""
import argparse
import contextlib
import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPARE = HERE.parent / "backstage-compare"
PG_BIN = Path(os.environ.get("PG_BIN", "/usr/lib/postgresql/16/bin"))
READER = {"authorization": "Bearer tbx_operations-rehearsal-0123456789"}
CONNECTOR = {"authorization": "Bearer conn_operations-rehearsal-0123456789"}
OWNED = "/v1/entities?kind=Component&limit=100&filter=entity.owner%3D%3D%27group%3Ag3%27"


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def descendants(pid):
    """The process and everything it started."""
    kids = subprocess.run(["pgrep", "-P", str(pid)], capture_output=True, text=True).stdout.split()
    return [pid, *(d for kid in kids for d in descendants(int(kid)))]


def wait(condition, what, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.02)
    raise AssertionError(f"{what}: not within {seconds} s")


def workspace(prefix):
    """A new directory that the postgres user can use too."""
    work = Path(tempfile.mkdtemp(prefix=prefix))
    if os.geteuid() == 0:
        shutil.chown(work, "postgres")
    work.chmod(0o755)
    return work


class Postgres:
    def __init__(self, work):
        self.data, self.port = work / "pg", port()
        self.url = f"postgres://postgres@127.0.0.1:{self.port}"
        self.run("initdb", "-A", "trust", "-U", "postgres", "-D", self.data)
        self.start()

    def run(self, program, *args, **more):
        command = [str(PG_BIN / program), *map(str, args)]
        if os.geteuid() == 0:
            command = ["runuser", "-u", "postgres", "--", *command]
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL, **more)

    def start(self):
        self.run("pg_ctl", "-D", self.data, "-w", "-l", self.data.parent / "pg.log",
                 "-o", f"-p {self.port} -k {self.data.parent}", "start")

    def stop(self):
        self.run("pg_ctl", "-D", self.data, "-m", "immediate", "-w", "stop")

    def signal(self, number):
        """Freeze or thaw every Postgres process: a host that stops answering without closing."""
        for pid in descendants(int((self.data / "postmaster.pid").read_text().split()[0])):
            with contextlib.suppress(ProcessLookupError):  # a connection may end meanwhile
                os.kill(pid, number)

    def sql(self, database, statement):
        return subprocess.run(["psql", f"{self.url}/{database}", "-qAt", "-c", statement], check=True,
                              capture_output=True, text=True).stdout.strip()

    def create(self, database):
        self.sql("postgres", f"CREATE DATABASE {database}")
        return f"{self.url}/{database}"


class Portal:
    def __init__(self, binary, url, log, directory=COMPARE / "portal", **environ):
        self.port = port()
        self.log = log
        with log.open("a") as out:
            self.process = subprocess.Popen(
                [binary, "serve", str(directory), "--listen", f"127.0.0.1:{self.port}"],
                stdout=out, stderr=out,
                env={**os.environ, "DATABASE_URL": url, "SEIKIKA_AUTH_MODE": "token", "NO_COLOR": "1",
                     "SEIKIKA_CONNECTORS": "off", "RUST_LOG": "warn",
                     "SEIKIKA_PATS": f"reader={READER['authorization'].split()[1]}",
                     "SEIKIKA_CONNECTOR_TOKENS": f"catalog={CONNECTOR['authorization'].split()[1]}",
                     **environ})

    def __enter__(self):
        return self

    def __exit__(self, *_):
        for pid in reversed(descendants(self.process.pid)):
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        self.process.wait()

    def call(self, path, body=None, headers=READER, timeout=30):
        """The status, headers and body of one request on its own connection."""
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=timeout)
        try:
            conn.request("GET" if body is None else "POST", path, body, headers)
            answer = conn.getresponse()
            return answer.status, dict(answer.getheaders()), answer.read()
        finally:
            conn.close()

    def status(self, path):
        try:
            return self.call(path)[0]
        except OSError:
            return 0

    def ready(self, seconds=60):
        wait(lambda: self.status("/readyz") == 200, "the portal is ready", seconds)
        return self

    def ingest(self, lines):
        """Send records as the catalog connector, and return the input version they became."""
        for _ in range(200):
            status, _, body = self.call("/v1/ingest", lines, CONNECTOR, timeout=300)
            if status != 503:
                break
            time.sleep(0.05)
        assert status in (200, 202), (status, body[:300])
        return json.loads(body)["input_version"]

    def published(self, version, seconds=120):
        """Wait until readers see the input version."""
        wait(lambda: self.status(f"/v1/snapshot?min_snapshot={version}") == 200, "publication", seconds)

    def rss(self):
        """Resident memory of the portal process alone, in MB."""
        status = Path(f"/proc/{self.process.pid}/status").read_text()
        return round(int(re.search(r"VmRSS:\s+(\d+)", status)[1]) / 1024, 1)


def system(title):
    """One record: a system with a new title."""
    return json.dumps({"type": "record", "kind": "system", "externalId": "catalog:system/s0",
                       "data": {"name": "s0", "title": title, "owner": "g0"}}).encode() + b"\n"


class Readers:
    """Clients that read in a loop, each on one kept-alive connection, and note every answer."""

    def __init__(self, portal, paths, clients=8, pause=0.0, timeout=15):
        self.portal, self.paths, self.pause, self.timeout = portal, paths, pause, timeout
        self.answers = []  # (when it ended, seconds it took, status or what went wrong, retry-after)
        self.stopping = threading.Event()
        self.threads = [threading.Thread(target=self.read, args=(i,), daemon=True) for i in range(clients)]

    def read(self, turn):
        conn = None
        while not self.stopping.is_set():
            path = self.paths[turn % len(self.paths)]
            turn += 1
            began, retry = time.monotonic(), None
            sent = False
            try:
                if conn is None:
                    conn = http.client.HTTPConnection("127.0.0.1", self.portal.port, timeout=self.timeout)
                    conn.connect()
                conn.request("GET", path, headers=READER)
                sent = True
                answer = conn.getresponse()
                answer.read()
                outcome, retry = answer.status, answer.getheader("retry-after")
                if answer.will_close:
                    conn = None
            except ConnectionRefusedError:
                outcome, conn = "refused", None
            except TimeoutError:
                outcome, conn = "timed out", None
            except (OSError, http.client.HTTPException) as e:
                # A server may close an idle connection just as a request is sent on it: the client
                # sees no byte of an answer and may retry a read. An answer cut short is worse.
                outcome, conn = f"{'cut' if sent else 'unsent'}: {type(e).__name__}", None
            now = time.monotonic()
            self.answers.append((now, now - began, outcome, retry))
            if self.pause or outcome == "refused":
                time.sleep(self.pause or 0.02)

    def __enter__(self):
        for thread in self.threads:
            thread.start()
        return self

    def __exit__(self, *_):
        self.stopping.set()
        for thread in self.threads:
            thread.join()

    def counts(self, since=0.0):
        out = {}
        for when, _, outcome, _ in self.answers:
            if when >= since:
                out[str(outcome)] = out.get(str(outcome), 0) + 1
        return out


class Rehearsal:
    def __init__(self, options, work):
        self.options, self.work = options, work
        self.postgres = Postgres(work)
        self.catalog = work / "catalog"
        subprocess.run([sys.executable, str(COMPARE / "gen.py"), str(options.components), str(self.catalog)],
                       check=True, stdout=subprocess.DEVNULL)

    def portal(self, database, binary=None, **environ):
        url = f"{self.postgres.url}/{database}"
        return Portal(binary or self.options.seikika, url, self.work / f"{database}.log", **environ)

    def loaded(self, database, binary=None, **environ):
        """A portal on a new database that serves the whole catalog."""
        self.postgres.create(database)
        portal = self.portal(database, binary, **environ)
        try:
            portal.ready()
            portal.published(portal.ingest((self.catalog / "catalog.ndjson").read_bytes()))
        except BaseException:
            portal.__exit__()
            raise
        return portal

    def reads(self):
        return [f"/v1/entities/component:c{i}" for i in range(0, 200, 7)] + [OWNED]

    # Each check returns what it measured and whether its bar was met.

    def stop(self):
        """SIGTERM while clients read, some of them waiting for a slow answer."""
        with self.loaded("stop") as portal, Readers(portal, self.reads()) as readers:
            time.sleep(1)
            # Asks for a version that is published only after the signal: in flight when it arrives.
            nxt = json.loads(portal.call("/v1/snapshot")[2])["input_version"] + 1
            with Readers(portal, [f"/v1/snapshot?min_snapshot={nxt}"], clients=4) as waiting:
                time.sleep(0.5)
                portal.ingest(system("published while stopping"))
                began = time.monotonic()
                portal.process.send_signal(signal.SIGTERM)
                portal.process.wait(30)
                took = time.monotonic() - began
                time.sleep(0.3)
        counts = {"reads": readers.counts(), "waiting": waiting.counts()}
        cut = sum(n for c in counts.values() for what, n in c.items() if what.startswith(("cut", "timed")))
        return {**counts, "cut": cut, "exitSeconds": round(took, 2)}, cut == 0 and took <= 10

    def outage(self, name, down, up, seconds):
        """What readers see while the database is away, and how soon reads work again."""
        with self.loaded(name) as portal, Readers(portal, self.reads(), pause=0.01) as readers:
            time.sleep(1)
            began = time.monotonic()
            down()
            health = []
            while time.monotonic() - began < seconds:
                health.append(portal.status("/healthz"))
                time.sleep(0.2)
            up()
            back = time.monotonic()
            def reads_work():
                ok = [w for w, _, outcome, _ in list(readers.answers) if outcome == 200 and w > back]
                return ok and ok[0]
            recovered = wait(reads_work, "a read after the outage") - back
            time.sleep(2)
            after = readers.counts(back + recovered + 1)
            title = f"after {name}"
            portal.published(portal.ingest(system(title)))
        during = [a for a in readers.answers if a[0] >= began and a[2] != 200]
        wrong = [a for a in during if a[2] != 503 or not a[3]]
        slowest = max((a[1] for a in readers.answers if a[0] >= began), default=0)
        ok = (not wrong and slowest <= 3 and recovered <= 5 and set(health) == {200} and set(after) == {"200"})
        return {"answers": readers.counts(began), "withoutRetryAfter": len(wrong), "slowestSeconds": round(slowest, 2),
                "recoverySeconds": round(recovered, 2), "healthz": sorted(set(health)),
                "aSecondAfterRecovery": after}, ok

    def postgres_down(self):
        """Postgres crashes and comes back 6 s later."""
        return self.outage("postgres_down", self.postgres.stop, self.postgres.start, 6)

    def postgres_frozen(self):
        """The database host stops answering for 12 s without closing its connections."""
        return self.outage("postgres_frozen", lambda: self.postgres.signal(signal.SIGSTOP),
                           lambda: self.postgres.signal(signal.SIGCONT), 12)

    def postgres_read_only(self):
        """A failover leaves the portal on a standby: reads go on, and a write is told to retry."""
        with self.loaded("read_only") as portal:
            self.postgres.sql("postgres", "ALTER DATABASE read_only SET default_transaction_read_only = on")
            self.postgres.sql("postgres", "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = 'read_only'")
            time.sleep(1)
            with Readers(portal, self.reads(), pause=0.01) as readers:
                status, headers, body = portal.call("/v1/ingest", system("refused"), CONNECTOR)
                time.sleep(2)
            self.postgres.sql("postgres", "ALTER DATABASE read_only RESET default_transaction_read_only")
            self.postgres.sql("postgres", "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = 'read_only'")
            portal.published(portal.ingest(system("after the failover")))
        ok = set(readers.counts()) == {"200"} and status == 503 and "retry-after" in headers
        return {"reads": readers.counts(), "write": status, "says": body.decode()[:300]}, ok

    def openfga_killed(self):
        """The authorization process dies while it answers every check."""
        with self.loaded("openfga_killed", SEIKIKA_AUTHZ_CHECKS="openfga") as portal:
            with Readers(portal, self.reads(), pause=0.01) as readers:
                time.sleep(1)
                began = time.monotonic()
                killed = [pid for pid in descendants(portal.process.pid)[1:]
                          if "openfga" in Path(f"/proc/{pid}/cmdline").read_text()]
                for pid in killed:
                    os.kill(pid, signal.SIGKILL)
                # A new snapshot forgets every decision, so reads need the process again.
                version = portal.ingest(system("without openfga"))
                time.sleep(12)
                after = readers.counts(began + 10)
        during = [a for a in readers.answers if a[0] >= began and a[2] != 200]
        wrong = [a for a in during if a[2] != 503]
        slowest = max(a[1] for a in readers.answers if a[0] >= began)
        return {"killed": len(killed), "version": version, "answers": readers.counts(began),
                "tenSecondsLater": after, "slowestSeconds": round(slowest, 2)}, (
                    bool(killed) and not wrong and set(after) == {"200"} and slowest <= 5)

    def slow_clients(self):
        """1,500 connections that never finish their request, beside ordinary readers."""
        with self.loaded("slow_clients") as portal:
            held = []
            for _ in range(1500):
                conn = socket.create_connection(("127.0.0.1", portal.port), timeout=5)
                conn.sendall(b"GET /v1/entities HTTP/1.1\r\nHost: x\r\n")
                held.append(conn)
            opened = time.monotonic()
            with Readers(portal, self.reads(), pause=0.01) as readers:
                time.sleep(3)
            times = sorted(a[1] for a in readers.answers)
            p95 = times[int(len(times) * 0.95)] * 1000

            def closed():
                gone = 0
                for conn in held:
                    conn.setblocking(False)
                    try:
                        gone += conn.recv(4096) is not None
                    except BlockingIOError:
                        pass
                    except OSError:
                        gone += 1
                return gone == len(held)
            try:
                wait(closed, "slow clients are let go", 60)
                released = round(time.monotonic() - opened, 1)
            except AssertionError:
                released = None
            for conn in held:
                conn.close()
        return {"reads": readers.counts(), "p95ms": round(p95, 1), "releasedAfterSeconds": released}, (
            set(readers.counts()) == {"200"} and p95 <= 50 and released is not None)

    def two_instances(self):
        """Clients read from two instances on one database while the catalog changes twice a second."""
        with self.loaded("shared") as first, self.portal("shared") as second:
            second.ready()
            with Readers(first, self.reads(), clients=4) as one, Readers(second, self.reads(), clients=4) as other:
                for n in range(20):
                    version = (first, second)[n % 2].ingest(system(f"change {n}"))
                    time.sleep(0.5)
                first.published(version)
                second.published(version)
        answers = one.answers + other.answers
        counts = {}
        for r in (one, other):
            for outcome, count in r.counts().items():
                counts[outcome] = counts.get(outcome, 0) + count
        slowest = round(max(took for _, took, _, _ in answers), 2)
        return {"reads": counts, "slowestSeconds": slowest}, set(counts) == {"200"} and slowest < 2

    def growth(self):
        """Many small changes: what stays behind in the database and in memory."""
        with self.loaded("growth") as portal:
            tables = "SELECT relname, n_live_tup FROM pg_stat_user_tables WHERE schemaname = 'seikika'"
            samples = []
            for i in range(self.options.batches):
                version = portal.ingest(system(f"change {i}"))
                if i % 10 == 9:
                    portal.published(version)
                if i % (self.options.batches // 10) == 0:
                    samples.append(portal.rss())
            time.sleep(2)
            samples.append(portal.rss())
            self.postgres.sql("growth", "ANALYZE")
            rows = dict(line.split("|") for line in self.postgres.sql("growth", tables).splitlines())
            history = {t: int(self.postgres.sql("growth", f"SELECT count(*) FROM seikika.{t}"))
                       for t in ("input_versions", "snapshots")}
        half = max(samples[len(samples) // 2:]) / max(samples[:len(samples) // 2])
        ok = max(history.values()) <= 1000 and half <= 1.15
        return {"batches": self.options.batches, "history": history, "rssMb": samples,
                "secondHalfOverFirst": round(half, 3), "rows": rows}, ok

    def restore(self):
        """A backup taken while the portal is written to, restored for a new instance."""
        with self.loaded("original") as portal:
            token = subprocess.run([self.options.seikika, "token", "create", "--user", "ann"], check=True, capture_output=True,
                                   text=True, env={**os.environ, "DATABASE_URL": f"{self.postgres.url}/original"}).stdout
            token = re.search(r"tbx_\S+", token)[0]
            stop = threading.Event()

            def write():
                n = 0
                while not stop.is_set():
                    portal.ingest(system(f"during the backup {n}"))
                    n += 1
            writer = threading.Thread(target=write)
            writer.start()
            time.sleep(1)
            dump = self.work / "backup.dump"
            subprocess.run([str(PG_BIN / "pg_dump"), "-Fc", "-f", str(dump), f"{self.postgres.url}/original"], check=True)
            stop.set()
            writer.join()
            want = json.loads(portal.call(OWNED)[2])["items"]
        began = time.monotonic()
        self.postgres.create("restored")
        subprocess.run([str(PG_BIN / "pg_restore"), "--exit-on-error", "-d", f"{self.postgres.url}/restored", str(dump)], check=True)
        with self.portal("restored") as portal:
            portal.ready()
            took = time.monotonic() - began
            same = json.loads(portal.call(OWNED)[2])["items"] == want
            kept = portal.call("/v1/me", headers={"authorization": f"Bearer {token}"})[0]
            portal.published(portal.ingest(system("after the restore")))
        return {"seconds": round(took, 2), "sameCatalog": same, "tokenStatus": kept}, same and kept == 200

    def upgrade(self):
        """The previous release's database under this build, then the previous release again."""
        if not self.options.previous:
            return {"skipped": "no --previous binary"}, None
        steps, want, served = {}, None, None
        for step, binary in (("previous", self.options.previous), ("this build", self.options.seikika),
                             ("rolled back", self.options.previous)):
            # The documented way back: approve the digest that is served now for the older release.
            approve = {"SEIKIKA_REPLACES_POLICY": served} if step == "rolled back" else {}
            portal = self.portal("upgrade", binary, **approve) if steps else self.loaded("upgrade", binary)
            with portal:
                began = time.monotonic()
                try:
                    portal.ready()
                except AssertionError:
                    steps[step] = {"ready": False, "log": portal.log.read_text()[-600:]}
                    return steps, False
                portal.published(portal.ingest(system(f"under {step}")))
                items = json.loads(portal.call(OWNED)[2])["items"]
                want = want or items
                served = json.loads(portal.call("/v1/snapshot")[2])["manifest_hash"]
                steps[step] = {"ready": True, "seconds": round(time.monotonic() - began, 2), "sameCatalog": items == want}
        return steps, all(s["sameCatalog"] for s in steps.values())

    def signals(self):
        """What /metrics says after traffic, and on a portal where nothing changes."""
        with self.loaded("signals") as portal:
            def scrape():
                out = {}
                for line in portal.call("/metrics")[2].decode().splitlines():
                    if line and not line.startswith("#"):
                        name, value = line.rsplit(" ", 1)
                        out[name] = float(value)
                return out
            for path in self.reads():
                portal.call(path)
            portal.call("/v1/entities/component:absent")
            portal.published(portal.ingest(system("counted")))
            time.sleep(8)
            seen = scrape()
        families = {re.split(r"[{]", name)[0] for name in seen}
        moved = {re.split(r"[{]", name)[0] for name, value in seen.items() if value}
        questions = {
            "requests by status": any("http" in f and "status" in n for n in seen for f in [n]),
            "request latency": any("http" in f and f.endswith("_bucket") for f in families),
            "database pool": any("pool" in f or "postgres" in f for f in families),
            "publication failures": any("publi" in f and "fail" in f for f in families),
        }
        lag = seen.get("seikika_snapshot_lag_seconds")
        return {"neverMoved": sorted(families - moved), "answers": questions, "quietPortalLagSeconds": lag}, (
            all(questions.values()) and lag is not None and lag < 2)


CHECKS = ["stop", "postgres_down", "postgres_frozen", "postgres_read_only", "openfga_killed", "slow_clients",
          "two_instances", "growth", "restore", "upgrade", "signals"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--seikika", default=str(ROOT / "target/release/seikika"))
    parser.add_argument("--previous", help="the release to upgrade from and roll back to")
    parser.add_argument("--components", type=int, default=1000)
    parser.add_argument("--batches", type=int, default=2000)
    parser.add_argument("--out", type=Path)
    parser.add_argument("checks", nargs="*", metavar="CHECK", help=", ".join(CHECKS))
    options = parser.parse_args()
    if unknown := set(options.checks) - set(CHECKS):
        parser.error(f"unknown checks: {', '.join(sorted(unknown))}")
    work = workspace("operations-")
    results, rehearsal = {}, Rehearsal(options, work)
    try:
        for name in options.checks or CHECKS:
            try:
                measured, met = getattr(rehearsal, name)()
            except Exception as e:  # a check that breaks is a result, and the next one still runs
                measured, met = {"error": f"{type(e).__name__}: {e}"}, False
            results[name] = {"met": met, **measured}
            print(json.dumps({name: results[name]}), flush=True)
    finally:
        rehearsal.postgres.signal(signal.SIGCONT)
        rehearsal.postgres.stop()
    print(f"logs: {work}", file=sys.stderr)
    if options.out:
        options.out.write_text(json.dumps(results, indent=2) + "\n")
    return 0 if all(r["met"] is not False for r in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
