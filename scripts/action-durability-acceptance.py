#!/usr/bin/env python3
"""Exercise served action admission and restart on a fresh, disposable PostgreSQL database."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager, suppress
import itertools
import json
import os
from pathlib import Path
import random
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

from action_playground_acceptance import exercise_playground


def wait(condition, message):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        result = condition()
        if result:
            return result
        time.sleep(0.05)
    raise AssertionError(message)


def request(url, path, body=None, user="ann"):
    req = Request(url + path, data=json.dumps(body).encode() if body is not None else None,
                  headers={"Content-Type": "application/json", "x-seikika-user": user,
                           "x-seikika-connector": "records"})
    try:
        with urlopen(req, timeout=10) as response:
            return response.status, json.load(response)
    except HTTPError as error:
        return error.code, json.load(error)


def expect(url, path, status, body=None):
    actual, data = request(url, path, body)
    assert actual == status, (path, actual, data)
    return data


def write_portal(work):
    manifest = {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "durability", "owner": "group:maintainers", "seikika": "0.1"},
        "connectors": [{"name": "records", "package": "fixture", "runtime": "remote",
                        "records": ["repo"], "notify": True}],
        "kinds": [{"name": "Repo", "identityFrom": ["connector:records"], "fields": {"reviewer": {"type": "string"}},
                   "sources": {"default": ["connector:records"]},
                   "map": [{"from": "records/repo", "id": "'repo:' + record.name", "set": "{'reviewer': record.reviewer}"}]}],
        "actions": [{"name": "mark", "kind": "Repo", "description": "Record a test marker",
                     "inputs": {"type": "object", "properties": {}}, "unverified": True,
                     "executor": {"type": "command",
                                  "run": "printf '%s\\n' \"$SEIKIKA_RUN_ID\" >> effects; "
                                         "while [ ! -e release ]; do sleep 0.1; done; "
                                         # PostgreSQL cannot store a NUL.
                                         "printf '%s' '{\"answer\": \"a\\u0000b\"}'"}}],
    }
    manifest["actions"].append({
        **manifest["actions"][0],
        "name": "reviewed-mark",
        "approval": "[entity.reviewer]",
    })
    preview_gate = {
        **manifest["actions"][0],
        "name": "gated-mark",
        "executor": {"type": "command", "preview": True,
                     "run": 'if [ "$SEIKIKA_PHASE" = preview ]; then '
                            'fail=; if [ -e fail-preview ]; then fail=1; fi; '
                            'if [ -e gate ]; then touch entered; while [ -e gate ]; do sleep 0.05; done; fi; '
                            'if [ -n "$fail" ]; then echo retired-preview-detail >&2; exit 7; fi; '
                            'else echo effect >> gated-effects; fi'},
    }
    manifest["actions"].extend([preview_gate, {**preview_gate, "name": "gated-reviewed-mark",
                                               "approval": "['user:bob']"}])
    (work / "seikika.yaml").write_text(json.dumps(manifest))


# Below the ports that systems give to connections, and each of them once in this process. A port
# the system calls free can go to another portal of a parallel run before this one listens on it.
ports = itertools.count(random.randrange(12000, 28000))


def free_port():
    for port in ports:
        with socket.socket() as sock, suppress(OSError):
            sock.bind(("127.0.0.1", port))
            return port


@contextmanager
def server(binary, database, work, name, *, environ=None):
    if environ is None:
        environ = os.environ
    address = "127.0.0.1:" + str(free_port())
    url = "http://" + address
    with (work / (name + ".log")).open("w+") as log:
        proc = subprocess.Popen([binary, "serve", ".", "--listen", address], cwd=work,
                                start_new_session=True, stdout=log, stderr=log,
                                env={**{k: v for k, v in environ.items() if k != "DATABASE_URL"},
                                     **({"DATABASE_URL": database} if database else {}),
                                     "SEIKIKA_AUTH_MODE": "dev", "SEIKIKA_CONNECTORS": "off",
                                     "SEIKIKA_STATE_DIR": str(work / name)})

        def ready():
            assert proc.poll() is None, f"{name} exited during startup"
            try:
                return request(url, "/readyz")[0] == 200
            except URLError:
                return False

        try:
            wait(ready, f"{name} did not become ready")
            yield url
        except Exception:
            log.seek(0)
            print(log.read(), file=sys.stderr)
            raise
        finally:
            # The test executor may be blocked in a subprocess after dispatch.
            with suppress(ProcessLookupError):
                os.killpg(proc.pid, signal.SIGKILL)
            proc.wait(timeout=5)


def publish_reviewer(url, reviewer, peers=()):
    version = expect(url, "/v1/ingest", 202, [
        {"type": "record", "kind": "repo", "externalId": "repo:sample",
         "data": {"name": "sample", "reviewer": reviewer}}
    ])["input_version"]
    # Each replica takes the exclusive publication lock, even when another
    # replica installed the same snapshot. Wait for both before the next
    # action so only the publication under test overlaps its preview.
    for replica in (url, *peers):
        entity = expect(replica, f"/v1/entities/repo:sample?min_snapshot={version}", 200)
        assert entity["fields"]["reviewer"] == reviewer, entity


def across_publication(url, work, path, body, user, reviewer, peers, meanwhile=lambda: None):
    """Send a request, and publish `reviewer` while the executor previews it. The server prepares
    the request again on the new snapshot, so the answer never comes from the superseded one."""
    gate, entered = work / "gate", work / "entered"
    assert not entered.exists()
    gate.touch()
    with ThreadPoolExecutor(1) as executor:
        pending_call = executor.submit(request, url, path, body, user)
        try:
            wait(entered.exists, "request never reached the executor preview")
            meanwhile()
            publish_reviewer(url, reviewer, peers)
        finally:
            gate.unlink()
        result = pending_call.result()
    entered.unlink()
    return result


def check_revision_fences(url, work, peers=()):
    inputs = {"entity": "repo:sample", "inputs": {}}
    for action, reviewer in [("gated-mark", "user:alice"), ("gated-reviewed-mark", "user:dan")]:
        base = "/v1/actions/" + action
        confirm = expect(url, base + "/previews", 200, inputs)["confirm_token"]
        path, body, user = base + "/runs", {**inputs, "confirm_token": confirm}, "ann"
        if action == "gated-reviewed-mark":
            pending = expect(url, path, 202, body)
            path, body, user = "/v1/runs/" + pending["id"] + "/approvals", {}, "bob"

        before = expect(url, "/v1/runs", 200)
        status, response = across_publication(url, work, path, body, user, reviewer, peers)
        if user == "ann":
            # The confirmed facts changed, so nothing is admitted.
            assert (status, response.get("code")) == (409, "preview-stale"), (status, response)
            assert expect(url, "/v1/runs", 200) == before
        else:
            # The approved effects are the same: the approval counts once, on the new snapshot.
            assert status == 200 and response["state"] != "awaiting_approval", (status, response)
            effects = work / "gated-effects"
            wait(effects.exists, "the approved run had no effect")
            assert effects.read_text().splitlines() == ["effect"]
            effects.unlink()
        assert not (work / "gated-effects").exists()

    check_failed_preparation(url, work, inputs, peers)


def inbox(url, user, query=""):
    status, page = request(url, "/v1/notifications" + query, user=user)
    assert status == 200, page
    return page["notifications"]


def check_connector_notice(urls):
    """Two instances receive the same message at once: people get it once, and read it once."""
    batch = [{"type": "notification", "id": "incident-1", "entity": "repo:sample",
              "title": "Checkout is slow", "to": ["user:cat"], "severity": "high"}]
    with ThreadPoolExecutor(4) as executor:
        sent = list(executor.map(lambda url: request(url, "/v1/ingest", batch), list(urls) * 4))
    assert all(status == 202 for status, _ in sent), sent
    for url in urls:
        notices = inbox(url, "cat")
        assert [n["title"] for n in notices] == ["Checkout is slow"], notices
        assert notices[0]["source"] == {"type": "connector", "name": "records"}
        assert expect_count(url, "cat") == 1
    seen = [{"id": notices[0]["id"], "revision": notices[0]["revision"]}]
    req = Request(urls[0] + "/v1/notifications/read", data=json.dumps({"notifications": seen}).encode(),
                  headers={"Content-Type": "application/json", "x-seikika-user": "cat"})
    with urlopen(req, timeout=10) as response:
        assert response.status == 204
    assert expect_count(urls[-1], "cat") == 0 and inbox(urls[-1], "cat")[0]["read"]
    expect(urls[-1], "/v1/ingest", 202, batch)
    assert expect_count(urls[0], "cat") == 0, "a resent message is not new"


def expect_count(url, user):
    return request(url, "/v1/notifications/unread", user=user)[1]["unread"]


def check_failed_preparation(url, work, inputs, peers):
    base = "/v1/actions/gated-mark"
    # Acquire a confirm token before changing the executor's response.
    confirm = expect(url, base + "/previews", 200, inputs)["confirm_token"]
    run = {**inputs, "confirm_token": confirm}
    failure = work / "fail-preview"
    failure.touch()
    try:
        # Current responses report the failed command without exposing its output.
        failure_status = "command exited with status 7"
        doc = expect(url, base + "/previews", 200, inputs)
        assert failure_status in str(doc["blockers"]) and doc["confirm_token"] is None
        assert "retired-preview-detail" not in str(doc)
        blocked = expect(url, base + "/runs", 409, run)
        assert blocked["code"] == "blocked" and failure_status in blocked["detail"]
        assert "retired-preview-detail" not in str(blocked)
        # Re-publish identical entity facts to advance the snapshot while keeping the confirm token
        # valid, and repair the executor meanwhile. The superseded failure must not be reported.
        reviewer = expect(url, "/v1/entities/repo:sample", 200)["fields"]["reviewer"]
        effects = work / "gated-effects"
        for endpoint, body, answer in (("previews", inputs, 200), ("runs", run, 202)):
            failure.touch()
            assert not effects.exists()
            status, response = across_publication(
                url, work, base + "/" + endpoint, body, "ann", reviewer, peers, failure.unlink)
            assert status == answer and not response.get("blockers"), (endpoint, status, response)
            assert failure_status not in str(response) and "retired-preview-detail" not in str(response)
        wait(effects.exists, "the confirmed run had no effect")
        assert effects.read_text().splitlines() == ["effect"]
        expect(url, base + "/runs", 409, run)
        effects.unlink()
    finally:
        failure.unlink(missing_ok=True)


def confirm_unheard(url, work, sql, action):
    """Confirm `action` so that it is stored, but its connection breaks before the server learns
    of it. Gives the run and what repeats the confirmation."""
    action, inputs = "/v1/actions/" + action, {"entity": "repo:sample", "inputs": {}}
    effects = (work / "effects").read_text()
    known = set(sql("SELECT id FROM seikika.runs").split())
    body = {**inputs, "confirm_token": expect(url, action + "/previews", 200, inputs)["confirm_token"]}
    # Postgres stores a change here and holds its answer, because this standby never confirms it.
    sql("ALTER SYSTEM SET synchronous_standby_names = 'absent'")
    sql("SELECT pg_reload_conf()")
    held = "FROM pg_stat_activity WHERE wait_event = 'SyncRep' AND query = 'COMMIT'"
    try:
        with ThreadPoolExecutor(1) as executor:
            confirmation = executor.submit(request, url, action + "/runs", body)
            wait(lambda: sql(f"SELECT count(*) {held}") != "0", "no confirmation is held")
            assert (work / "effects").read_text() == effects, "it ran before it was stored"
            # Another change of the portal may be held as well.
            wait(lambda: confirmation.done() or sql(f"SELECT pg_terminate_backend(pid) {held}") and False,
                 "the confirmation got no answer")
            status, answer = confirmation.result()
    finally:
        sql("ALTER SYSTEM RESET synchronous_standby_names")
        sql("SELECT pg_reload_conf()")
    [run] = set(sql("SELECT id FROM seikika.runs").split()) - known
    assert status == 503 and run in answer["detail"], (status, answer, run)
    return run, lambda: request(url, action + "/runs", body)


def check_lost_connections(urls, work, sql):
    """A run whose lease the database lost keeps going, and what it did is stored."""
    action, inputs = "/v1/actions/mark", {"entity": "repo:sample", "inputs": {}}
    release, effects = work / "release", (work / "effects").read_text()
    release.unlink()
    token = expect(urls[0], action + "/previews", 200, inputs)["confirm_token"]
    run = expect(urls[0], action + "/runs", 202, {**inputs, "confirm_token": token})["id"]
    wait(lambda: (work / "effects").read_text() == effects + run + "\n", "the run did not start")
    sql("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE pid <> pg_backend_pid() "
        "AND datname = current_database()")
    # Another instance cannot know that the run goes on. This one must not give it up.
    time.sleep(12)
    release.touch()
    ended = wait(lambda: (doc := expect(urls[0], "/v1/runs/" + run, 200))["state"] == "unverified" and doc,
                 "the outcome was not stored")
    assert "a\ufffdb" in json.dumps(ended, ensure_ascii=False), ended
    assert (work / "effects").read_text() == effects + run + "\n", "it ran twice"
    for url in urls:
        assert [n["state"] for n in inbox(url, "ann") if n["run"] == run] == ["unverified"]


def check_lost_confirmation(url, work, sql):
    """A run whose confirmation got no answer is never started without another decision."""
    unfinished = ("confirmed", "awaiting_approval", "approved", "running")

    def ended():
        doc = expect(url, "/v1/runs/" + run, 200)
        return doc if doc["state"] not in unfinished else None

    effects = (work / "effects").read_text()
    run, repeat = confirm_unheard(url, work, sql, "mark")
    settled = wait(ended, "the stored run was not settled")
    assert settled["state"] == "failed" and "unknown" in settled["error"].lower(), settled
    status, answer = repeat()
    assert status == 409 and run in answer["detail"], (status, answer)
    assert (work / "effects").read_text() == effects, "a run that was not accepted took effect"

    # One that needs an approval can still be approved, and then runs once.
    publish_reviewer(url, "user:bob")
    run, repeat = confirm_unheard(url, work, sql, "reviewed-mark")
    assert expect(url, "/v1/runs/" + run, 200)["state"] == "awaiting_approval"
    assert repeat()[0] == 409, "its token is spent"
    status, answer = request(url, f"/v1/runs/{run}/approvals", {}, user="bob")
    assert status == 200, (status, answer)
    settled = wait(ended, "the approved run did not end")
    assert (work / "effects").read_text() == effects + run + "\n", settled


def exercise(binary, database, work):
    def sql(statement):
        return subprocess.check_output(["psql", "-XAtq", "-v", "ON_ERROR_STOP=1",
                                        database, "-c", statement], text=True).strip()

    assert sql("SELECT to_regclass('seikika.runs') IS NULL") == "t", "use a fresh database"
    with tempfile.TemporaryDirectory(prefix="seikika-playground-") as directory:
        exercise_playground(binary, Path(directory), sql, server, expect, request, wait)
    write_portal(work)
    base = "/v1/actions/mark"
    inputs = {"entity": "repo:sample", "inputs": {}}
    with ExitStack() as stack:
        peers = [stack.enter_context(ExitStack()), stack.enter_context(ExitStack())]
        urls = [peer.enter_context(server(binary, database, work, f"node-{i}"))
                for i, peer in enumerate(peers)]
        version = expect(urls[0], "/v1/ingest", 202, [
            {"type": "record", "kind": "repo", "externalId": "repo:sample", "data": {"name": "sample", "reviewer": "user:bob"}}
        ])["input_version"]
        for url in urls:
            expect(url, f"/v1/entities/repo:sample?min_snapshot={version}", 200)

        def preview():
            return {**inputs, "confirm_token": expect(urls[0], base + "/previews", 200, inputs)["confirm_token"]}

        # Exercise a native write rejection after token processing has started.
        sql("ALTER TABLE seikika.runs ADD CONSTRAINT test_no_admission CHECK (false) NOT VALID")
        rejected = preview()
        expect(urls[0], base + "/runs", 503, rejected)
        sql("ALTER TABLE seikika.runs DROP CONSTRAINT test_no_admission")
        assert sql("SELECT count(*) FROM seikika.runs") == "0"
        assert sql("SELECT count(*) FROM seikika.spent_tokens") == "0"
        assert not (work / "effects").exists()

        barrier = threading.Barrier(2)

        def confirm(url):
            barrier.wait(timeout=10)
            return request(url, base + "/runs", rejected)

        with ThreadPoolExecutor(2) as executor:
            results = list(executor.map(confirm, urls))
        assert sorted(status for status, _ in results) == [202, 409], results
        owner = next(i for i, (status, _) in enumerate(results) if status == 202)
        run_id = results[owner][1]["id"]
        effects = work / "effects"
        wait(lambda: effects.exists() and effects.read_text().splitlines(), "missing admitted effect")
        assert effects.read_text().splitlines() == [run_id]
        assert sql("SELECT id FROM seikika.runs") == run_id
        assert sql("SELECT count(*) FROM seikika.spent_tokens") == "1"

        peer = 1 - owner
        peers[peer].close()
        reader = stack.enter_context(server(binary, database, work, "peer-restarted"))
        active = expect(reader, "/v1/runs/" + run_id, 200)
        assert active["state"] in ("confirmed", "running", "dispatched"), active

        peers[owner].close()
        (work / "release").touch()
        recovered = stack.enter_context(server(binary, database, work, "owner-restarted"))
        def interrupted():
            restored = expect(recovered, "/v1/runs/" + run_id, 200)
            return restored if restored["state"] == "failed" else None

        restored = wait(interrupted, "abandoned run was not recovered")
        assert "unknown" in restored["error"].lower(), restored
        expect(recovered, base + "/runs", 409, rejected)
        assert effects.read_text().splitlines() == [run_id]
        assert sql("SELECT id FROM seikika.runs") == run_id
        # The recovered run tells its requester once, whichever instance they ask.
        for replica in (reader, recovered):
            assert [(n["run"], n["state"]) for n in inbox(replica, "ann")] == [(run_id, "failed")]
        check_connector_notice((reader, recovered))
        reviewed = "/v1/actions/reviewed-mark"
        token = expect(reader, reviewed + "/previews", 200, inputs)["confirm_token"]
        pending = expect(reader, reviewed + "/runs", 202, {**inputs, "confirm_token": token})
        assert pending["state"] == "awaiting_approval", pending
        approval_path = "/v1/runs/" + pending["id"] + "/approvals"
        for replica in (reader, recovered):
            waiting = inbox(replica, "bob", "?unread=true")
            assert [(n["event"], n["run"]) for n in waiting] == [("approval", pending["id"])], waiting
            assert inbox(replica, "cat", "?unread=true") == []

        def approve(url):
            barrier.wait(timeout=10)
            return request(url, approval_path, {}, user="bob")

        with ThreadPoolExecutor(2) as executor:
            decisions = list(executor.map(approve, (reader, recovered)))
        assert sum(200 <= status < 300 for status, _ in decisions) == 1, decisions
        assert any(status in (403, 409) for status, _ in decisions), decisions
        wait(lambda: expect(reader, "/v1/runs/" + pending["id"], 200)["state"] == "unverified",
             "approved action did not complete")
        for replica in (reader, recovered):
            assert inbox(replica, "bob") == [], "the approval was given"
            assert [n["run"] for n in inbox(replica, "ann")] == [pending["id"], run_id]
        expected_effects = [run_id, pending["id"]]
        assert effects.read_text().splitlines() == expected_effects

        # A rule can select different approvers from new facts without changing its definition.
        changed = expect(reader, reviewed + "/previews", 200, inputs)
        pending = expect(reader, reviewed + "/runs", 202, {**inputs, "confirm_token": changed["confirm_token"]})
        version = expect(reader, "/v1/ingest", 202, [
            {"type": "record", "kind": "repo", "externalId": "repo:sample",
             "data": {"name": "sample", "reviewer": "user:carol"}}
        ])["input_version"]
        for replica in (reader, recovered):
            expect(replica, f"/v1/entities/repo:sample?min_snapshot={version}", 200)
        _, result = request(recovered, "/v1/runs/" + pending["id"] + "/approvals", {}, user="bob")
        assert result.get("state") == "failed" and "stale" in result["error"], result
        assert effects.read_text().splitlines() == expected_effects
        check_revision_fences(reader, work, peers=(recovered,))
        check_lost_connections((reader, recovered), work, sql)
        check_lost_confirmation(reader, work, sql)
    print("PASS PostgreSQL durable admission, concurrent approvals, recovery, and revision fences")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="seikika-actions-") as directory:
        binary = Path(sys.argv[1]).resolve()
        work = Path(directory)
        write_portal(work)
        with server(binary, None, work, "file-mode") as url:
            publish_reviewer(url, "user:bob")
            check_connector_notice((url,))
            check_revision_fences(url, work)
        print("PASS file-backed action admission and approval revision fences")
    with tempfile.TemporaryDirectory(prefix="seikika-actions-pg-") as directory:
        exercise(binary, sys.argv[2], Path(directory))
