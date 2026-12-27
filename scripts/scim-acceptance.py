#!/usr/bin/env python3
"""Provision people and groups into two portal instances through two SCIM connectors, the way Entra
ID and Okta send them, while processes die and answers get lost. Then compare what each person can
open with what the provider says.

Usage: scripts/scim-acceptance.py SEIKIKA_BINARY DATABASE_URL [CHECK…]
The database must be fresh and disposable, and `seikika-connector-scim` beside the binary. Name
checks (functions below) to run only those. SEIKIKA_SCIM_SEED repeats a run, SEIKIKA_SCIM_CHANGES
sets how many random changes it makes.
"""

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from http.client import HTTPException
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import itertools
import json
import os
from pathlib import Path
import random
import signal
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.parse import quote
from urllib.request import Request, urlopen

MODEL = """model
  schema 1.1
type user
type group
  relations
    define member: [user, group#member]
type portal
  relations
    define admin: [user]
type project
  relations
    define team: [group#member]
    define can_view: team
"""
USER = "urn:ietf:params:scim:schemas:core:2.0:User"
GROUPS = [f"team-{n}" for n in range(8)]
TOKEN = "scim-acceptance"
DOWN = (URLError, HTTPException, OSError)


def manifest():
    return {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "scim", "owner": "group:team-0", "seikika": "0.1"},
        "connectors": [
            {"name": "idp", "package": "builtin:scim", "runtime": "remote", "records": ["user", "group"]},
            {"name": "work", "package": "fixture", "runtime": "remote", "records": ["project"]},
        ],
        "kinds": [
            {"name": "User", "identityFrom": ["connector:idp"], "sources": {"default": ["connector:idp"]},
             "map": [{"from": "idp/user", "id": "'user:' + record.login",
                      "set": "{'name': record.name, 'email': record.email, "
                             "'externalIds': has(record.externalId) ? ['idp:' + record.externalId] : []}"}]},
            {"name": "Group", "identityFrom": ["connector:idp"], "sources": {"default": ["connector:idp"]},
             "map": [{"from": "idp/group", "id": "'group:' + record.slug",
                      "set": "{'title': record.displayName, 'members': record.members, 'memberGroups': "
                             "has(record.memberGroups) ? record.memberGroups.map(g, 'group:' + g) : []}"}]},
            {"name": "Project", "identityFrom": ["connector:work"], "fields": {"team": {"type": "string"}},
             "sources": {"default": ["connector:work"]},
             "map": [{"from": "work/project", "id": "'project:' + record.team", "set": "{'team': record.team}"}]},
        ],
        "authz": {"model": "model.fga", "tuples": [
            {"static": [{"user": "user:root", "relation": "admin", "object": "portal:scim"}]},
            {"kind": "Project", "emit": "[{'user': 'group:' + entity.team + '#member', 'relation': 'team', 'object': entity.id}]"}]},
    }


def call(url, method="GET", body=None, headers=None, timeout=60):
    data = None if body is None else json.dumps(body).encode()
    head = {"content-type": "application/json", **(headers or {})}
    try:
        with urlopen(Request(url, data=data, headers=head, method=method), timeout=timeout) as r:
            return r.status, json.loads(r.read() or b"null")
    except HTTPError as e:
        return e.code, json.loads(e.read() or b"null")


def wait(condition, message, seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if result := condition():
                return result
        except DOWN:
            pass
        time.sleep(0.02)
    raise AssertionError(message() if callable(message) else message)


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Process:
    """A program that is killed without warning and started again at the same address."""

    def __init__(self, command, log, **more):
        self.command, self.log, self.more = command, log, more
        self.lock = threading.Lock()
        self.process = None
        self.start()

    def start(self):
        with self.log.open("a") as log:
            self.process = subprocess.Popen(self.command, stdout=log, stderr=log, **self.more)

    def kill(self):
        self.process.kill()
        self.process.wait(timeout=10)

    def restart(self):
        with self.lock:
            self.kill()
            self.start()

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        self.kill()
        if kind:
            print(f"--- {self.log.name}\n{self.log.read_text()[-3000:]}", file=sys.stderr)


class Wire(BaseHTTPRequestHandler):
    """What is between the connectors and the portal. It passes each request to one instance or the
    other, and `trouble` says how often it loses one, loses the answer, or delivers late."""

    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True  # it would add 40 ms to each answer
    portals, trouble, late = [], 0.0, []
    turn = itertools.count()

    def log_message(self, *_):
        pass

    def forward(self, body):
        """Asks an instance that is up. One that dies in between may have stored the batch."""
        keep = {k: v for k, v in self.headers.items() if k.lower() not in ("host", "content-length", "connection")}
        for _ in range(len(self.portals)):
            portal = self.portals[next(Wire.turn) % len(self.portals)]
            try:
                request = Request(portal + self.path, data=body, headers=keep, method=self.command)
                with urlopen(request, timeout=40) as r:
                    return r.status, r.read()
            except HTTPError as e:
                return e.code, e.read()
            except URLError as e:
                if not isinstance(e.reason, ConnectionRefusedError):
                    break
            except DOWN:
                break
        return 502, b"{}"

    def answer(self):
        length = int(self.headers.get("content-length") or 0)
        body = self.rfile.read(length) if length else None
        fate = random.random() if self.command == "POST" and "register" not in str(body)[:40] else 1
        if fate < self.trouble / 3:
            status, answer = 502, b"{}"
        elif fate < self.trouble * 2 / 3:
            self.forward(body)
            status, answer = 504, b"{}"
        elif fate < self.trouble:
            # The connector hears that it failed, and the portal gets it a moment later.
            def deliver():
                time.sleep(random.uniform(0.05, 1.5))
                self.late.append(self.forward(body)[0])
            threading.Thread(target=deliver).start()
            status, answer = 504, b"{}"
        else:
            status, answer = self.forward(body)
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(answer)))
        try:
            self.end_headers()
            self.wfile.write(answer)
        except OSError:
            self.close_connection = True  # the connector was killed

    do_GET = do_POST = answer


class World:
    """The processes, and one provider's view of its people and groups."""

    def __init__(self, stack, binary, database, work):
        self.binary, self.database, self.hired = binary, database, itertools.count()
        portal = work / "portal"
        portal.mkdir()
        (portal / "seikika.yaml").write_text(json.dumps(manifest()))
        (portal / "model.fga").write_text(MODEL)
        self.portals, self.connectors, self.scim = [], [], []
        for n in range(2):
            address = f"127.0.0.1:{free_port()}"
            self.portals.append(stack.enter_context(Process(
                [binary, "serve", ".", "--listen", address], work / f"portal-{n}.log", cwd=portal,
                env={**os.environ, "DATABASE_URL": database, "HOSTNAME": f"portal-{n}", "SEIKIKA_AUTH_MODE": "dev",
                     "SEIKIKA_CONNECTORS": "", "SEIKIKA_STATE_DIR": str(work / f"state-{n}"), "NO_COLOR": "1",
                     "RUST_LOG": "warn"})))
            Wire.portals.append("http://" + address)
            wait(lambda: call(Wire.portals[-1] + "/readyz")[0] == 200, "the portal did not start", 60)
        wire = ThreadingHTTPServer(("127.0.0.1", 0), Wire)
        wire.daemon_threads = True
        threading.Thread(target=wire.serve_forever, daemon=True).start()
        self.wire = f"http://127.0.0.1:{wire.server_port}"
        for n in range(2):
            address = f"127.0.0.1:{free_port()}"
            self.connectors.append(stack.enter_context(Process(
                [Path(binary).with_name("seikika-connector-scim"), "--seikika", self.wire, "--listen", address],
                work / f"scim-{n}.log", env={**os.environ, "SEIKIKA_SCIM_TOKEN": TOKEN})))
            self.scim.append(f"http://{address}/scim/v2/")
        projects = [{"type": "record", "kind": "project", "externalId": f"project:{g}", "data": {"team": g}} for g in GROUPS]
        status, answer = call(Wire.portals[0] + "/v1/ingest", "POST", projects, {"x-seikika-connector": "work"})
        assert status < 300, answer
        self.turn = itertools.count()
        # What the provider holds: login and whether they are active, and each group's member ids.
        self.people, self.objects, self.groups, self.names = {}, {}, {}, {}
        self.tries = 0

    # The provider's side.

    def ask(self, method, path, body=None, connector=None):
        """Sends a request until it is answered, as a provider does in its next cycle."""
        for attempt in itertools.count():
            url = self.scim[(next(self.turn) if connector is None else connector) % 2]
            try:
                status, answer = call(url + path, method, body, {"authorization": f"Bearer {TOKEN}"})
                if status < 500:
                    return status, answer, attempt
                assert status == 503, (method, path, status, answer)
            except DOWN:
                pass
            self.tries += 1
            assert attempt < 200, f"{method} {path} was never answered"
            time.sleep(0.05)

    def create(self, endpoint, name, body):
        attribute = "userName" if endpoint == "Users" else "displayName"
        status, made, _ = self.ask("POST", endpoint, {attribute: name, **body})
        if status == 409:
            # The try before was stored, and its answer lost. Both providers look the name up.
            query = quote(f'{attribute} eq "{name}"')
            status, page, _ = self.ask("GET", f"{endpoint}?filter={query}")
            assert page["totalResults"] == 1, page
            return page["Resources"][0]["id"]
        assert status == 201, made
        return made["id"]

    def patch(self, path, *operations):
        schema = "urn:ietf:params:scim:api:messages:2.0:PatchOp"
        status, answer, _ = self.ask("PATCH", path, {"schemas": [schema], "Operations": operations})
        assert status in (200, 204), (path, operations, status, answer)

    def hire(self, login):
        external = f"object-{next(self.hired)}"
        person = self.create("Users", login, {
            "active": True, "displayName": login.title(), "externalId": external})
        self.people[person], self.objects[person] = [login, True], external
        return person

    def activate(self, person, active, rng=random):
        login = self.people[person][0]
        ways = [
            lambda: self.patch(f"Users/{person}", {"op": "Replace", "path": "active", "value": str(active)}),
            lambda: self.patch(f"Users/{person}", {"op": "replace", "value": {"active": active}}),
            lambda: self.patch(f"Users/{person}", {"op": "replace", "value": {f"{USER}:active": active}}),
            lambda: self.ask("PUT", f"Users/{person}", {
                "id": person, "userName": login, "active": active, "externalId": self.objects[person]}),
        ]
        rng.choice(ways)()
        self.people[person][1] = active

    def fire(self, person):
        """The provider deletes someone. It may not say who their groups still list."""
        status, answer, tries = self.ask("DELETE", f"Users/{person}")
        assert status == 204 or tries and status == 404, answer
        del self.people[person]

    def rename(self, person, login):
        self.patch(f"Users/{person}", {"op": "Replace", "path": "userName", "value": login})
        self.people[person][0] = login

    def join(self, group, *ids):
        self.patch(f"Groups/{group}", {"op": "Add", "path": "members", "value": [{"value": i} for i in ids]})
        self.groups[group].update(ids)

    def leave(self, group, *ids, rng=random):
        listed = [{"op": "Remove", "path": "members", "value": [{"value": i} for i in ids]}]
        each = [{"op": "remove", "path": f'members[value eq "{i}"]'} for i in ids]
        self.patch(f"Groups/{group}", *rng.choice([listed, each]))
        self.groups[group].difference_update(ids)

    def replace(self, group, ids):
        body = {"displayName": self.names[group], "members": [{"value": i} for i in ids]}
        status, answer, _ = self.ask("PUT", f"Groups/{group}", body)
        assert status == 200, answer
        self.groups[group] = set(ids)

    def found(self, name):
        group = self.create("Groups", name, {})
        self.groups[group], self.names[group] = set(), name
        return group

    def disband(self, group):
        status, answer, tries = self.ask("DELETE", f"Groups/{group}")
        assert status == 204 or tries and status == 404, answer
        del self.groups[group], self.names[group]

    # What follows from it, and what the portal says.

    def expected(self):
        """The projects each login may open: those of the groups it is in, also through others."""
        out = defaultdict(set)
        for group, name in self.names.items():
            seen, ahead = set(), [group]
            while ahead:
                one = ahead.pop()
                if one in seen:
                    continue
                seen.add(one)
                for member in self.groups[one]:
                    if member in self.groups:
                        ahead.append(member)
                    elif self.people.get(member, (None, False))[1]:
                        out[self.people[member][0]].add(name)
        return out

    @staticmethod
    def opens(login, instance=0):
        """The teams whose project this person finds in the catalog."""
        status, page = call(f"{Wire.portals[instance]}/v1/entities?kind=Project&limit=100", headers={"x-seikika-user": login})
        assert status == 200, (login, status, page)
        return {item["id"].removeprefix("project:") for item in page["items"]}

    def token(self, name):
        """A personal access token, as an operator issues it."""
        command = [self.binary, "token", "create", "--user", name]
        done = subprocess.run(command, env={**os.environ, "DATABASE_URL": self.database}, capture_output=True, text=True)
        assert done.returncode == 0, done.stderr
        return done.stdout.strip()

    @staticmethod
    def can(login, team, instance=0, token=None):
        path = f"/v1/entities/project:{team}"
        who = {"authorization": f"Bearer {token}"} if token else {"x-seikika-user": login}
        status, answer = call(Wire.portals[instance] + path, headers=who)
        assert status in (200, 403, 404), answer
        return status == 200

    def differences(self, logins):
        expected = self.expected()
        out = []
        for instance in range(2):
            for login in logins:
                held = self.opens(login, instance)
                if held != expected[login]:
                    out.append(f"{login} at instance {instance}: opens {sorted(held)}, should {sorted(expected[login])}")
        return out

    def agrees(self, logins, seconds=30):
        wait(lambda: not self.differences(logins), lambda: "\n".join(self.differences(logins)), seconds)


def removals_are_prompt(w):
    """Every way to take access away, from the provider's request to the refusal at each instance."""
    group, outer = w.found("team-0"), w.found("team-1")
    w.join(outer, group)
    took = []
    ways = {
        "a member leaves": lambda p: w.leave(group, p),
        "a person is deactivated": lambda p: w.activate(p, False),
        "a person is deleted": w.fire,
        "a group is replaced": lambda p: w.replace(group, w.groups[group] - {p}),
        "a person is renamed": lambda p: w.rename(p, w.people[p][0] + "-new"),
    }
    for n, (what, way) in enumerate(list(ways.items()) * 2):
        login = f"prompt-{n}"
        person = w.hire(login)
        w.join(group, person)
        for instance, team in itertools.product(range(2), ("team-0", "team-1")):
            wait(lambda: w.can(login, team, instance), f"{login} never got in")
        start = time.monotonic()
        way(person)
        for instance, team in itertools.product(range(2), ("team-0", "team-1")):
            wait(lambda: not w.can(login, team, instance), f"{what}, and {login} still opens {team}", 10)
        took.append(time.monotonic() - start)
    lose = f"prompt-{len(took)}"
    person = w.hire(lose)
    w.join(group, person)
    w.agrees([lose])
    w.leave(outer, group)
    wait(lambda: w.opens(lose) == {"team-0"}, "a group that left another still counts there")
    w.disband(group)
    w.disband(outer)
    w.agrees([lose])
    assert max(took) < 5, took
    return f"{len(took)} removals took {statistics.median(took):.2f} s, at most {max(took):.2f} s"


def tokens_end_with_the_person(w):
    """A token that nobody used yet stops when its owner leaves, serves them again when they come
    back, and never serves somebody new who got their login."""
    group = w.found("team-2")

    def everywhere(token, opens, why):
        for instance in range(2):
            wait(lambda: w.can(None, "team-2", instance, token) == opens, why, 10)

    took = []
    for n, leave in enumerate([lambda p: w.activate(p, False), w.fire]):
        login = f"token-{n}"
        person = w.hire(login)
        w.join(group, person)
        w.agrees([login])
        token = w.token(login)
        start = time.monotonic()
        leave(person)
        everywhere(token, False, f"the token of {login} still opens the project")
        took.append(time.monotonic() - start)
        if person in w.people:
            w.activate(person, True)
            everywhere(token, True, f"{login} came back, and their token did not")
            w.fire(person)
        # A token belongs to whoever has the name in the catalog that is served when it is issued.
        everywhere(token, False, f"{login} is gone, and their token still opens the project")
        w.join(group, w.hire(login))
        w.agrees([login])
        everywhere(w.token(login), True, f"the new {login} never got in")
        for instance in range(2):
            assert not w.can(None, "team-2", instance, token), f"an old token opens what the new {login} may"
    w.disband(group)
    return f"at most {max(took):.2f} s"


def random_changes_with_failures(w):
    """Several requests at a time, while instances and connectors die and answers get lost. Every
    change the provider was told is stored has to hold, and nothing else."""
    changes = int(os.environ.get("SEIKIKA_SCIM_CHANGES", "160"))
    rng = random.Random(random.random())
    logins = [f"person-{n}" for n in range(12)]
    spare = itertools.count()
    used = set(logins)
    for name in GROUPS:
        w.found(name)
    for login in logins:
        w.hire(login)
    done = threading.Event()

    def trouble():
        while not done.wait(rng.uniform(0.3, 1.2)):
            rng.choice(w.connectors + w.portals[:1]).restart()

    def person_changes(person, seed):
        r = random.Random(seed)
        match r.randrange(6):
            case 0 | 1:
                w.activate(person, not w.people[person][1], r)
            case 2:
                login = f"renamed-{next(spare)}"
                used.add(login)
                w.rename(person, login)
            case 3:
                login = w.people[person][0]
                w.fire(person)
                # Somebody new with the login of the person who left is in none of their groups.
                w.hire(login)
            case _:
                w.activate(person, True, r)

    def group_changes(group, seed):
        r = random.Random(seed)
        everyone = list(w.people) + [g for g in w.groups if g != group]
        some = r.sample(everyone, r.randint(1, 4))
        match r.randrange(6):
            case 0 | 1:
                w.join(group, *some)
            case 2 | 3 if w.groups[group]:
                w.leave(group, *r.sample(sorted(w.groups[group]), 1), rng=r)
            case 4:
                w.replace(group, some)
            case 5 if r.random() < 0.3:
                name = w.names[group]
                w.disband(group)
                w.join(w.found(name), *some)
            case _:
                w.join(group, *some)

    Wire.trouble = 0.2
    monkey = threading.Thread(target=trouble)
    monkey.start()
    try:
        with ThreadPoolExecutor(4) as pool:
            for _ in range(changes // 8):
                # Requests about different resources can overtake each other, as a provider's do.
                people = rng.sample(sorted(w.people), 4)
                groups = rng.sample(sorted(w.groups), 4)
                work = [(person_changes, p) for p in people] + [(group_changes, g) for g in groups]
                for result in [pool.submit(what, one, rng.random()) for what, one in work]:
                    result.result()
    finally:
        done.set()
        monkey.join()
        Wire.trouble = 0
    for one in Wire.portals:
        wait(lambda: call(one + "/readyz")[0] == 200, "an instance did not come back", 60)
    w.agrees(sorted(used))
    # What was sent late has arrived by now, and changed nothing.
    time.sleep(2)
    assert not w.differences(sorted(used)), w.differences(sorted(used))
    refused = Wire.late.count(409)
    assert not any(s == 200 for s in Wire.late) or refused, Wire.late
    return (f"{changes} changes, {w.tries} requests sent again, {len(Wire.late)} batches delivered late "
            f"({refused} refused)")


def a_portal_that_is_down(w):
    """The provider is told to try again, never that a change is stored or that nobody exists."""
    group = w.found("team-3") if "team-3" not in w.names.values() else next(g for g, n in w.names.items() if n == "team-3")
    person = w.hire("outage")
    w.join(group, person)
    w.agrees(["outage"])
    for portal in w.portals:
        portal.kill()
    head = {"authorization": f"Bearer {TOKEN}"}
    start = time.monotonic()
    with ThreadPoolExecutor(2) as pool:
        gone = pool.submit(call, w.scim[0] + f"Users/{person}", "DELETE", None, head)
        look = pool.submit(call, w.scim[1] + f"Users/{person}", "GET", None, head)
        assert (gone.result()[0], look.result()[0]) == (503, 503), (gone.result(), look.result())
    took = time.monotonic() - start
    for portal in w.portals:
        portal.start()
    for one in Wire.portals:
        wait(lambda: call(one + "/readyz")[0] == 200, "an instance did not come back", 60)
    w.fire(person)
    w.agrees(["outage"])
    return f"answered 503 after {took:.0f} s"


def everything_survives_a_restart_of_both(w):
    for one in w.connectors:
        one.kill()
    for one in w.portals:
        one.restart()
    for one in w.connectors:
        one.start()
    for one in Wire.portals:
        wait(lambda: call(one + "/readyz")[0] == 200, "an instance did not come back", 60)
    logins = [login for login, _ in w.people.values()]
    w.agrees(logins)
    for connector in range(2):
        for endpoint, held in (("Users", w.people), ("Groups", w.groups)):
            _, page, _ = w.ask("GET", f"{endpoint}?count=1000", connector=connector)
            assert {r["id"] for r in page["Resources"]} == set(held)


CHECKS = [removals_are_prompt, tokens_end_with_the_person, random_changes_with_failures, a_portal_that_is_down, everything_survives_a_restart_of_both]


def main():
    binary, database, *names = sys.argv[1:]
    chosen = [check for check in CHECKS if not names or check.__name__ in names]
    assert chosen, f"no such check: {names}"
    seed = int(os.environ.get("SEIKIKA_SCIM_SEED") or random.randrange(1 << 30))
    print(f"seed {seed}", flush=True)
    random.seed(seed)
    with tempfile.TemporaryDirectory() as work, ExitStack() as stack:
        world = World(stack, str(Path(binary).resolve()), database, Path(work))
        for check in chosen:
            start = time.monotonic()
            said = check(world)
            print(f"ok {check.__name__.replace('_', ' ')} ({time.monotonic() - start:.1f} s)"
                  + (f": {said}" if said else ""), flush=True)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
    main()
