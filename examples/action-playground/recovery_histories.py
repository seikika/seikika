"""Bounded recovery schedules for two reviewers of the same payments rollback."""
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from contextlib import contextmanager
from http.client import HTTPConnection, RemoteDisconnected
from itertools import product
import json
import os
import subprocess
from threading import Barrier
import time
from urllib.parse import urlsplit
from uuid import uuid4


def local_pg_env():
    # libpq and SQLx may take a host address from the environment even for a URI
    # with an explicit hostname. Keep authentication settings for the local instance.
    return {k: v for k, v in os.environ.items() if k not in ("PGHOSTADDR", "PGSERVICE", "PGSERVICEFILE")}


@contextmanager
def case_database(admin_url):
    """Use an isolated database for each history, retained across that history's restarts."""
    if admin_url is None:
        yield None
        return
    admin = urlsplit(admin_url)
    if admin.scheme not in ("postgres", "postgresql") or admin.hostname not in ("127.0.0.1", "::1", "localhost"):
        raise ValueError("use the URL of a local disposable PostgreSQL server")
    if admin.password is not None:
        raise ValueError("use pgpass or PGPASSWORD instead of including a password in the URL")
    if admin.query or admin.fragment:
        raise ValueError("local PostgreSQL URL must have no connection overrides or fragment")
    name = "seikika_replay_" + uuid4().hex
    psql = ["psql", "-Xq", "-v", "ON_ERROR_STOP=1", "-d", admin_url, "-c"]
    subprocess.run([*psql, "CREATE DATABASE " + name], env=local_pg_env(), check=True)
    try:
        yield admin._replace(path="/" + name).geturl()
    finally:
        subprocess.run([*psql, "DROP DATABASE " + name], env=local_pg_env(), check=True)


def histories():
    for boundary, retry, order in product(
        ("pending", "partial", "preparing", "executing", "effect-applied", "completed"), ("before", "after"), ("bob-first", "carol-first")
    ):
        lead = "approve" if order == "bob-first" else "carol"
        race = "race-" + order
        events = ["preview", "submit"]
        complete = ["finish", "first", "second", "refresh"]
        if boundary == "partial":
            events.append(lead)
        if boundary in ("executing", "effect-applied", "completed"):
            events.append(race)
        if boundary == "effect-applied":
            events.append("first")
        if boundary == "completed":
            events.extend(complete)
        cut = "cut-" + order if boundary == "preparing" else "crash"
        events.extend(["duplicate", cut] if retry == "before" else [cut, "duplicate"])
        if boundary in ("executing", "effect-applied"):
            # Recover the interrupted attempt twice, then make an explicitly new request.
            events += ["crash", "edit", "preview", "submit"]
        if boundary != "completed":
            events += [race, *complete]
        yield {"name": f"recovery-{boundary}-{retry}-{order}", "example": "rollback",
               "boundary": boundary, "retry": retry, "events": events}


def approve_together(request, portal, path, event, interrupt=None):
    users = ["bob", "carol"] if event.endswith("bob-first") else ["carol", "bob"]
    start = Barrier(len(users))
    origin = time.monotonic_ns()

    def first_request(user):
        # Send part of each real HTTP body before releasing either caller. Both requests
        # are then in flight and neither server handler can finish parsing its JSON yet.
        connection = HTTPConnection(urlsplit(portal).netloc, timeout=10)
        try:
            connection.putrequest("POST", path + "/approvals")
            connection.putheader("Content-Type", "application/json")
            connection.putheader("Content-Length", "2")
            connection.putheader("X-Seikika-User", user)
            connection.endheaders(b"{")
            start.wait(timeout=5)
            connection.send(b"}")
            response = connection.getresponse()
            return response.status, json.loads(response.read())
        finally:
            connection.close()

    def call(user):
        retries = []
        deadline = time.monotonic() + 4
        while True:
            began = time.monotonic_ns() - origin
            try:
                if retries:
                    status, response = request(portal, path + "/approvals", {}, user=user)
                else:
                    status, response = first_request(user)
            except (RemoteDisconnected, ConnectionResetError):
                if interrupt is None:
                    raise
                return {"actor": user, "transport": "connection-lost", "retries": retries,
                        "interval": [began, time.monotonic_ns() - origin]}
            interval = [began, time.monotonic_ns() - origin]
            result = {"actor": user, "http": status, "response": response, "retries": retries, "interval": interval}
            if response.get("code") != "run-busy":
                return result
            # PG can refuse a contended lease before the first partial grant is committed.
            # Retry a still-needed grant; a worker already acting on a quorum keeps its lease.
            _, current = request(portal, path)
            if current["state"] != "awaiting_approval" or "user:" + user in current["approval"]["approved_by"]:
                return result
            assert time.monotonic() < deadline, "partial approver did not release the lease"
            retries.append({"http": status, "code": response["code"], "interval": interval})
            time.sleep(0.01)

    with ThreadPoolExecutor(len(users)) as pool:
        futures = [pool.submit(call, user) for user in users]
        if interrupt:
            done, pending = wait(futures, timeout=5, return_when=FIRST_COMPLETED)
            assert len(done) == len(pending) == 1, "exactly one approval must have returned"
            first = done.pop().result()
            assert first["http"] == 200 and first["response"]["state"] == "awaiting_approval"
            interrupt()
        return [future.result() for future in futures]


def check_outcome(case, checkpoints, runs):
    # Outcomes fixed by the schedule, independently of either implementation's journal.
    boundary = case["boundary"]
    crashes = [cp for cp in checkpoints if cp["event"] == "crash" or cp["event"].startswith("cut-")]
    for cp in crashes:
        run = cp["run"]
        expected = {"pending": (0, "awaiting_approval", 0), "partial": (1, "awaiting_approval", 0),
                    "preparing": (1, "awaiting_approval", 0), "executing": (2, "failed", 1), "effect-applied": (2, "failed", 1), "completed": (2, "succeeded", 1)}[boundary]
        actual = (len(run["approval"]["approved_by"]), run["state"], len(cp["receipts"]))
        assert actual == expected, (case["name"], actual, expected)
        if boundary == "preparing":
            assert sum(call.get("transport") == "connection-lost" for call in cp["concurrent"]) == 1
        if boundary in ("executing", "effect-applied"):
            assert "effect is unknown" in run["error"], run
    final = checkpoints[-1]
    assert final["run"]["state"] == "succeeded" and final["run"]["verification"]["held"]
    assert len(runs) == (2 if boundary in ("executing", "effect-applied") else 1)
    assert sorted(receipt["run"] for receipt in final["receipts"]) == sorted(runs)
    for run in runs.values():
        assert sorted(run["approval"]["approved_by"]) == ["user:bob", "user:carol"]
    for cp in checkpoints:
        if cp["event"] == "duplicate":
            stale = boundary == "completed" or boundary == "effect-applied" and case["retry"] == "after"
            assert (cp["http"], cp["rejection"]) == (409, "preview-stale" if stale else "token-used"), cp
