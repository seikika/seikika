#!/usr/bin/env python3
"""Kill, freeze and roll portal instances that share one PostgreSQL database, in the middle of
connector work, and check that nothing runs twice and nothing is lost.

Usage: scripts/connector-ha-acceptance.py SEIKIKA_BINARY DATABASE_URL [CHECK…]
The database must be fresh and disposable. Name checks (functions below) to run only those.

Three instances serve one portal with an in-image connector (`probe`, a program this script
writes) and a remote one (`wire`, which this script plays over HTTP, sending each request to
another instance as a load balancer would).
"""

from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from http.client import HTTPException
import itertools
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

REPOS = 40
# The probe appends one line per event to `events`, and stops where a `hold-*` file tells it to.
PROBE = '''#!/usr/bin/env python3
import json, os, sys, threading, time
work = json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"])["work"]
def say(**m): print(json.dumps(m), flush=True)
def note(*words):
    with open(work + "/events", "a") as f: f.write(" ".join(map(str, words)) + "\\n")
def hold(name):
    while os.path.exists(work + "/hold-" + name): time.sleep(0.05)
def handle(c):
    cid = c["command_id"]
    done = {"type": "complete", "command_id": cid, "status": "succeeded"}
    if c["command"] == "resync":
        note("scan", cid, os.getpid())
        for i in range(%(repos)d):
            say(type="record", kind="repo", externalId=f"repo:{i}", command_id=cid, data={"name": f"r{i}"})
            if i == %(repos)d // 2:
                time.sleep(0.3)
                note("half", cid, os.getpid())
                hold("scan")
        say(type="snapshot_complete", kind="repo", command_id=cid)
    elif c["command"] == "refresh":
        for x in c["external_ids"]:
            say(type="record", kind="repo", externalId=x, command_id=cid, data={"name": "r" + x[5:]})
    elif c["command"] == "preview":
        done["effects"] = [{"resource": "probe:mark", "operation": "update"}]
    elif c["command"] == "run":
        note("run", c["run_id"], os.getpid())
        hold("run")
    say(**done)
def work_through(queue):
    while True:
        queue["ready"].acquire()
        handle(queue["items"].pop(0))
queue = {"ready": threading.Semaphore(0), "items": []}
threading.Thread(target=work_through, args=(queue,), daemon=True).start()
note("start", os.getpid())
say(type="register", protocol="v1", connector="probe", version="1", instance=str(os.getpid()),
    capabilities={"resync": ["repo"], "refresh": {"repo": ["external_ids"]}, "actions": {a: {"preview": True} for a in ("mark", "reviewed-mark")} | {"blind-mark": {}}})
for line in sys.stdin:
    c = json.loads(line)
    if c.get("type") == "command" and c["command"] != "cancel":
        say(type="ack", command_id=c["command_id"])
        queue["items"].append(c)
        queue["ready"].release()
os._exit(0)
''' % {"repos": REPOS}


def manifest(work, title):
    def action(name, connector, **more):
        return {"name": name, "kind": "Repo", "description": title, "unverified": True,
                "inputs": {"type": "object", "properties": {}},
                "executor": {"type": "connector", "connector": connector, "identity": "service"}, **more}
    return {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "ha", "owner": "group:maintainers", "seikika": "0.1"},
        "connectors": [
            {"name": "probe", "package": "./probe", "runtime": "in-image", "records": ["repo"],
             "config": {"work": str(work)}, "freshness": {"repo": "1h"}},
            {"name": "wire", "package": "fixture", "runtime": "remote", "records": ["note"]},
        ],
        "kinds": [{"name": "Repo", "identityFrom": ["connector:probe"],
                   "fields": {"name": {"type": "string"}},
                   "sources": {"default": ["connector:probe"]},
                   "map": [{"from": "probe/repo", "id": "'repo:' + record.name", "set": "{'name': record.name}"}]}],
        "actions": [action("mark", "probe"), action("blind-mark", "probe"), action("reviewed-mark", "probe", approval="['user:bob']"),
                    action("wire-mark", "wire")],
    }


def call(url, path, body=None, *, user="ann", connector=None, headers=None, timeout=40):
    head = {"content-type": "application/json", "x-seikika-user": user, **(headers or {})}
    if connector:
        head["x-seikika-connector"] = connector
    data = None if body is None else json.dumps(body).encode()
    try:
        with urlopen(Request(url + path, data=data, headers=head), timeout=timeout) as r:
            return r.status, json.load(r)
    except HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def ok(url, path, body=None, **more):
    """Like a client, ask again while the catalog and its permissions synchronize. A confirm token
    starts one run however often it is sent."""
    deadline = time.monotonic() + 15
    while True:
        status, doc = call(url, path, body, **more)
        if status != 503 or time.monotonic() > deadline:
            break
        time.sleep(0.1)
    assert 200 <= status < 300, (path, status, doc)
    return doc


def wait(condition, message, seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.05)
    raise AssertionError(message)


class Instance:
    """One `seikika serve` process."""

    def __init__(self, binary, database, portal, name, **environ):
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            address = f"127.0.0.1:{sock.getsockname()[1]}"
        self.name, self.url, self.log = name, "http://" + address, portal.parent / f"{name}.log"
        with self.log.open("w") as log:
            self.process = subprocess.Popen(
                [binary, "serve", ".", "--listen", address], cwd=portal, stdout=log, stderr=log,
                env={**os.environ, "DATABASE_URL": database, "HOSTNAME": name, "SEIKIKA_AUTH_MODE": "dev", "SEIKIKA_CONNECTORS": "",
                     "SEIKIKA_STATE_DIR": str(portal.parent / f"{name}.state"),
                     # The probe connector writes its log beside the portal.
                     "SEIKIKA_CONNECTOR_FILES": "open",
                     "SEIKIKA_SHUTDOWN_GRACE_SECONDS": "20",
                     "RUST_LOG": "warn,seikika_api::control=debug", "NO_COLOR": "1", **environ})

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        if self.alive():
            self.process.kill()
        self.process.wait(timeout=5)
        if kind:
            print(f"--- {self.name}\n{self.log.read_text()[-4000:]}", file=sys.stderr)

    def alive(self):
        return self.process.poll() is None

    def ready(self):
        assert self.alive(), f"{self.name} exited\n{self.log.read_text()}"
        try:
            return call(self.url, "/readyz")[0] == 200
        except (URLError, HTTPException, OSError):
            return False

    def signal(self, number):
        self.process.send_signal(number)

    def role(self):
        return ok(self.url, "/v1/connectors")["control"]["role"]


class Portal:
    """The instances that are up, and the evidence they leave."""

    def __init__(self, stack, binary, database, work):
        self.stack, self.binary, self.database, self.work = stack, binary, database, work
        self.names = itertools.count()
        self.up = []
        self.directory = work / "portal"
        self.write(self.directory, "first")

    def write(self, directory, title):
        directory.mkdir()
        (directory / "probe").write_text(PROBE)
        (directory / "probe").chmod(0o755)
        (directory / "seikika.yaml").write_text(json.dumps(manifest(self.work, f"Mark a repository, {title} version")))

    def start(self, directory=None, **environ):
        one = self.stack.enter_context(
            Instance(self.binary, self.database, directory or self.directory, f"node-{next(self.names)}", **environ))
        wait(one.ready, f"{one.name} did not become ready")
        self.up.append(one)
        return one

    def leader(self, seconds=30):
        return wait(lambda: next((i for i in self.up if i.role() == "leader"), None), "no instance leads", seconds)

    def standbys(self):
        lead = self.leader()
        return [i for i in self.up if i is not lead]

    def kill(self, one):
        self.up.remove(one)
        one.signal(signal.SIGKILL)
        one.process.wait(timeout=5)

    def sql(self, statement):
        return subprocess.check_output(
            ["psql", "-XAtq", "-v", "ON_ERROR_STOP=1", self.database, "-c", statement], text=True).strip()

    def events(self, *start):
        path = self.work / "events"
        lines = [line.split() for line in path.read_text().splitlines()] if path.exists() else []
        return [words for words in lines if words[:len(start)] == list(start)]

    def hold(self, name):
        (self.work / f"hold-{name}").touch()

    def release(self, name):
        (self.work / f"hold-{name}").unlink()

    def probes(self):
        """Connector processes alive now."""
        return [pid for _, pid in self.events("start") if self.running(pid)]

    @staticmethod
    def running(pid):
        try:
            return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
        except FileNotFoundError:
            return False

    def run(self, one, action="mark"):
        body = {"entity": "repo:r1", "inputs": {}}
        path = f"/v1/actions/{action}"

        def attempt():
            token = ok(one.url, path + "/previews", body)["confirm_token"]
            status, doc = call(one.url, path + "/runs", {**body, "confirm_token": token})
            # After a takeover the connector takes a moment to register. A preview from before
            # that lists no effects, so confirming it is refused: a person previews again.
            # Nothing is recorded with a 503 either.
            if status == 503 or doc.get("code") == "preview-stale":
                return None
            assert status == 202, (path, status, doc)
            return doc["id"]
        return wait(attempt, f"{action} was not admitted")

    def ended(self, run, seconds=40):
        def look():
            doc = ok(self.up[-1].url, f"/v1/runs/{run}")
            return doc if doc["state"] in ("failed", "succeeded", "unverified", "cancelled") else None
        return wait(look, f"run {run} did not end", seconds)

    def repos(self):
        return int(self.sql("SELECT count(*) FROM seikika.raw_records WHERE connector='probe' AND kind='repo'"))


class Wire:
    """The remote connector: each request goes to the next instance, retried on another."""

    def __init__(self, portal):
        self.portal, self.turn, self.batch, self.runs = portal, itertools.count(), 0, []
        self.held, self.stopped = threading.Event(), threading.Event()
        self.held.set()

    def send(self, path, body=None, headers=None):
        for _ in range(60):
            up = list(self.portal.up)
            one = up[next(self.turn) % len(up)]
            try:
                status, doc = call(one.url, path, body, connector="wire", headers=headers)
                if status < 500:
                    assert status < 300, (path, status, doc)
                    return doc
            except (URLError, HTTPException, OSError):
                pass
            time.sleep(0.2)
        raise AssertionError(f"no instance took {path}")

    def post(self, *messages):
        self.batch += 1
        return self.send("/v1/ingest", list(messages),
                         {"seikika-instance": "wire-1", "seikika-batch": str(self.batch)})

    def register(self):
        welcome = self.send("/v1/ingest", [{
            "type": "register", "protocol": "v1", "connector": "wire", "version": "1",
            "instance": "wire-1", "capabilities": {"actions": {"wire-mark": {"preview": True}}}}])
        assert welcome["welcome"]["type"] == "welcome", welcome

    def serve(self):
        while not self.stopped.is_set():
            for c in self.send("/v1/connectors/wire/commands?wait=1")["commands"]:
                self.post({"type": "ack", "command_id": c["command_id"]})
                if c["command"] == "run":
                    self.runs.append(c["run_id"])
                    self.held.wait(60)
                self.post({"type": "complete", "command_id": c["command_id"], "status": "succeeded"})


def steady_state(p):
    p.leader()
    wait(lambda: p.repos() == REPOS, "the first scan did not finish")
    wait(lambda: all(i.ready() for i in p.up), "not every instance is ready")
    assert len(p.probes()) == 1, "one connector process for all instances"
    assert len(p.events("scan")) == 1, p.events("scan")
    for one in p.up:
        wait(lambda: call(one.url, "/v1/entities/repo:r39")[0] == 200, f"{one.name} lacks the catalog")
    refresh = ok(p.standbys()[0].url, "/v1/entities/repo:r1/refresh", {})["commands"][0]
    for one in p.up:
        done = wait(lambda: (lambda c: c if c[0] == 200 and c[1]["completed_version"] else None)(
            call(one.url, f"/v1/commands/{refresh}?wait=10")), f"{one.name} does not know the refresh")
        assert done[1]["status"] == "succeeded", done


def actions_from_any_instance(p):
    runs = [p.run(one) for one in p.up]
    assert all(p.ended(r)["state"] == "unverified" for r in runs), runs
    assert sorted(r for _, r, _ in p.events("run")) == sorted(runs)
    # Two people approve the same run on two instances.
    run = p.run(p.up[0], "reviewed-mark")
    with ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(lambda i: call(i.url, f"/v1/runs/{run}/approvals", {}, user="bob")[0], p.up[:2]))
    assert sum(a < 300 for a in answers) == 1, answers
    assert p.ended(run)["state"] == "unverified"
    assert len(p.events("run", run)) == 1


def leader_dies_during_a_run(p):
    lead, other = p.leader(), p.standbys()[0]
    p.hold("run")
    run = p.run(other)
    wait(lambda: p.events("run", run), "the run did not start")
    before = time.monotonic()
    p.kill(lead)
    p.leader()
    took = time.monotonic() - before
    p.release("run")
    doc = p.ended(run)
    assert doc["state"] == "failed" and "effect is unknown" in json.dumps(doc), doc
    after = p.run(other)
    assert p.ended(after)["state"] == "unverified"
    assert len(p.events("run", run)) == 1, p.events("run", run)
    wait(lambda: len(p.probes()) == 1, "one connector process after the takeover")
    assert len(p.events("scan")) == 1, "a takeover does not repeat a scan its freshness policy covers"
    p.start()
    return f"another instance led after {took:.1f} s"


def leader_dies_during_a_scan(p):
    p.hold("scan")
    halves = len(p.events("half"))
    ok(p.leader().url, "/v1/ingest", connector="probe",
       body=[{"type": "record", "kind": "repo", "externalId": "repo:gone", "data": {"name": "gone"}}])
    # The next leader reads this when it takes over, and finds the last scan too old.
    p.sql("""UPDATE seikika.connector_state SET state = jsonb_set(state, '{last_read,repo}', '1')
             WHERE connector = 'probe'""")
    p.kill(p.leader())
    wait(lambda: len(p.events("half")) > halves, "the scan did not start")
    p.start()
    p.kill(p.leader())
    p.leader()
    p.release("scan")
    wait(lambda: p.sql("SELECT count(*) FROM seikika.raw_records WHERE external_id = 'repo:gone'") == "0",
         "the repeated scan did not remove the record the source no longer has")
    assert p.repos() == REPOS, "a scan split across two leaders deleted records"
    command = p.events("half")[-1][1]
    assert len(p.events("scan", command)) == 2, "the interrupted scan is delivered again under its own id"
    p.start()


def a_remote_run_outlives_the_leader(p, wire):
    wire.held.clear()
    owner = p.standbys()[0]
    run = p.run(owner, "wire-mark")
    wait(lambda: run in wire.runs, "the remote run did not start")
    p.kill(p.leader())
    p.leader()
    wire.held.set()
    assert p.ended(run)["state"] == "unverified", p.ended(run)
    assert wire.runs.count(run) == 1
    p.start()


def a_frozen_leader_changes_nothing(p):
    lead = p.leader()
    p.hold("run")
    run = p.run(p.standbys()[0])
    wait(lambda: p.events("run", run), "the run did not start")
    lead.signal(signal.SIGSTOP)
    p.up.remove(lead)
    p.leader()
    p.release("run")
    lead.signal(signal.SIGCONT)
    p.up.append(lead)
    wait(lambda: lead.role() == "standby", "the resumed leader kept its role")
    assert p.ended(run)["state"] == "failed"
    assert len(p.events("run", run)) == 1
    wait(lambda: len(p.probes()) == 1, "the resumed leader kept its connector process")
    assert sum(i.role() == "leader" for i in p.up) == 1


def an_owner_dies_before_its_run_is_delivered(p):
    owner, other = p.standbys()[:2]
    p.hold("run")
    first = p.run(other)
    wait(lambda: p.events("run", first), "the first run did not start")
    # The connector carries out one command at a time and does not preview this action, so the run
    # is admitted at once and waits in the queue.
    second = p.run(owner, "blind-mark")
    wait(lambda: p.sql(f"SELECT count(*) FROM seikika.connector_commands WHERE state->'body'->>'run_id' = '{second}'") == "1",
         "the second run was not queued")
    p.kill(owner)
    assert p.ended(second)["state"] == "failed"
    p.release("run")
    assert p.ended(first)["state"] == "unverified"
    third = p.run(other)
    assert p.ended(third)["state"] == "unverified"
    assert not p.events("run", second), "a run that was failed must not start later"
    p.start()


def approved_actions_while_leaders_die(p):
    """People request and approve runs on every instance while the catalog is published again all
    the time and two leaders are killed. Each run takes effect at most once, and none is lost."""
    turn, over = itertools.count(), threading.Event()
    refused = []  # requests this check sent again

    def anywhere(path, body=None, user="ann", accept=()):
        """Send to the next instance, as a load balancer does. `accept`: refusals that say an
        earlier copy of this request, whose answer was lost, counted."""
        for _ in range(150):
            up = list(p.up)
            one = up[next(turn) % len(up)]
            try:
                status, doc = call(one.url, path, body, user=user)
            except (URLError, HTTPException, OSError):
                status, doc = 0, {}
            if 200 <= status < 300 or (status, doc.get("code")) in accept:
                return doc
            assert status in (0, 500, 503), (path, status, doc)
            if status and doc.get("code") == "snapshot-not-ready":
                refused.append(path)
            time.sleep(0.2)
        raise AssertionError(f"no instance answered {path}")

    def publish():
        for n in itertools.count():
            if over.wait(0.3):
                return
            anywhere("/v1/runs")  # an instance is up
            try:
                call(p.up[n % len(p.up)].url, "/v1/ingest", connector="wire", body=[
                    {"type": "record", "kind": "note", "externalId": "note:1", "data": {"n": n}}])
            except (URLError, HTTPException, OSError):
                pass

    def person(n):
        done = []
        while not over.is_set():
            body = {"entity": f"repo:r{n}", "inputs": {}}
            token = anywhere("/v1/actions/reviewed-mark/previews", body)["confirm_token"]
            doc = anywhere("/v1/actions/reviewed-mark/runs", {**body, "confirm_token": token},
                           accept=[(409, "token-used"), (409, "preview-stale")])
            if doc.get("code") == "preview-stale":
                # Previewed before the next leader's connector registered: the server warned that it
                # could not list the effects, and refuses the run now that it can. Preview again.
                continue
            if "id" not in doc:  # admitted, but the answer was lost with its instance
                known = {r for r, _ in done}
                mine = anywhere(f"/v1/runs?entity=repo:r{n}")["runs"]
                doc = next(r for r in mine if r["id"] not in known)
            run = doc["id"]
            decided = {"code": "run-busy"}
            for _ in range(600):
                if decided.get("code") == "run-busy":
                    # Another copy of the approval holds the run, or died with its instance before
                    # it was saved. Only asking again tells which.
                    decided = anywhere(f"/v1/runs/{run}/approvals", {}, user="bob",
                                       accept=[(403, "not-an-approver"), (409, "run-busy")])
                doc = anywhere(f"/v1/runs/{run}")
                if doc["state"] in ("failed", "succeeded", "unverified"):
                    break
                time.sleep(0.1)
            done.append((run, doc))
        return done

    with ThreadPoolExecutor(7) as pool:
        churn = pool.submit(publish)
        people = [pool.submit(person, n) for n in range(2, 8)]
        try:
            for _ in range(2):
                time.sleep(4)
                p.kill(p.leader())
                p.start()
                p.leader()
            time.sleep(4)
        finally:
            over.set()
        churn.result()
        runs = [r for one in people for r in one.result()]
    took_effect = {r for _, r, _ in p.events("run")}
    for run, doc in runs:
        assert doc["state"] in ("unverified", "failed"), doc
        assert len(p.events("run", run)) <= 1, f"{run} ran twice"
        if doc["state"] == "unverified":
            assert run in took_effect, f"{run} reported an effect it did not have"
        elif "preview_stale" in doc["error"]:
            # The next leader's connector registered between the confirmation and the run, so the
            # effects that were approved are not the ones it lists now. Refused, and nothing ran.
            assert run not in took_effect, f"{run} was refused but had an effect"
        else:
            assert "unknown" in json.dumps(doc), doc
    failed = sum(doc["state"] == "failed" for _, doc in runs)
    assert len(runs) - failed >= 10, f"only {len(runs) - failed} runs finished"
    return f"{len(runs)} runs, {failed} cut off by a kill or refused, and reported so, {len(refused)} requests sent again after a 503"


def a_rolling_upgrade(p):
    """Replace every instance with one that has a new manifest, while actions keep coming."""
    old = list(p.up)
    # A restart of the same configuration first: the leader finishes its run before it stops.
    lead = p.leader()
    p.hold("run")
    run = p.run(p.standbys()[0])
    own = p.run(lead, "wire-mark")
    wait(lambda: p.events("run", run), "the run did not start")
    lead.signal(signal.SIGTERM)
    wait(lambda: not lead.ready(), "a stopping instance reports ready")
    time.sleep(1)
    assert lead.alive(), "the leader stopped in the middle of a run"
    p.release("run")
    p.up.remove(lead)
    old.remove(lead)
    before = time.monotonic()
    p.leader()
    took = time.monotonic() - before
    assert lead.process.wait(timeout=20) == 0
    assert p.ended(run)["state"] == "unverified" and p.ended(own)["state"] == "unverified"
    assert took < 5, f"a clean handover took {took:.1f} s"

    p.write(p.work / "next", "second")
    new = [p.start(p.work / "next") for _ in range(3)]
    for one in old:
        p.up.remove(one)
    assert p.leader() in new, "connector control did not move with the policy"
    # An instance with a replaced policy refuses reads, so a load balancer must stop using it.
    assert not any(i.ready() for i in old)
    runs = []
    for one in old:
        one.signal(signal.SIGTERM)
        runs.append(p.run(new[len(runs) % 3]))
        assert one.process.wait(timeout=20) == 0
    assert all(p.ended(r)["state"] == "unverified" for r in runs)
    assert all(len(p.events("run", r)) == 1 for r in runs)
    wait(lambda: len(p.probes()) == 1, "one connector process after the upgrade")
    return f"clean handover in {took:.1f} s"


def exercise(binary, database, work, only):
    with ExitStack() as stack:
        p = Portal(stack, binary, database, work)
        for _ in range(3):
            p.start()
        wire = Wire(p)
        wire.register()
        with ThreadPoolExecutor(1) as pool:
            served = pool.submit(wire.serve)
            try:
                for check in [
                    (steady_state, p), (actions_from_any_instance, p), (leader_dies_during_a_run, p),
                    (leader_dies_during_a_scan, p), (a_remote_run_outlives_the_leader, p, wire),
                    (a_frozen_leader_changes_nothing, p), (an_owner_dies_before_its_run_is_delivered, p),
                    (approved_actions_while_leaders_die, p), (a_rolling_upgrade, p),
                ]:
                    if only and check[0].__name__ not in only and check[0] is not steady_state:
                        continue
                    started = time.monotonic()
                    detail = check[0](*check[1:])
                    name = check[0].__name__.replace("_", " ")
                    print(f"PASS {name}{f': {detail}' if detail else ''} ({time.monotonic() - started:.0f} s)", flush=True)
                    assert not served.done(), served.result()
            finally:
                wire.stopped.set()
                wire.held.set()
        served.result()
        # Every run the database admitted reached a connector at most once.
        delivered = [r for _, r, _ in p.events("run")] + wire.runs
        assert len(delivered) == len(set(delivered)), "a run was delivered twice"
        assert p.sql("SELECT count(*) FROM seikika.connector_calls WHERE reply IS NULL") == "0"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="seikika-ha-") as directory:
        exercise(Path(sys.argv[1]).resolve(), sys.argv[2], Path(directory), sys.argv[3:])
    print("connector HA acceptance: PASS")
