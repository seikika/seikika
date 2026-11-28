"""Exercise real child-process failure, restart, deadlines and required confinement."""

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shlex
import socket
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError

from check import AREA, DATA, NAME, PORTAL, RECORD, UID, api, clean_env, run


def emit(message_type, **fields):
    print(json.dumps({"type": message_type, **fields}), flush=True)


def connector():
    cfg = json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"])
    work = Path(cfg["work"])
    mode = cfg["mode"]
    (work / "pid").write_text(str(os.getpid()))
    if mode == "quiet-before-register":
        time.sleep(15)
        return
    if mode == "recovery" and not (work / "started").exists():
        (work / "started").touch()
        time.sleep(45)  # Silent startup exceeds the supervisor's registration deadline.
        return
    emit(
        "register",
        connector=NAME,
        version="1",
        instance=str(os.getpid()),
        capabilities={
            "resync": ["dashboard"],
            "refresh": {"dashboard": ["external_ids"]},
        },
    )
    for line in sys.stdin:
        command = json.loads(line)
        cid = command["command_id"]
        emit("ack", command_id=cid)
        if mode == "quiet-after-ack":
            time.sleep(15)
            return
        if mode in {"broken-json", "broken-schema", "wrong-kind"}:
            rejected_scan(work, mode, cid)
            continue
        if mode == "recovery" and not (work / "first-command").exists():
            (work / "first-command").write_text(json.dumps([os.getpid(), cid]))
            os.close(1)
            time.sleep(15)  # Closed stdout is independent of process exit.
            return
        if (
            mode == "recovery"
            and command["command"] == "refresh"
            and not (work / "refresh").exists()
        ):
            (work / "refresh").touch()
            time.sleep(90)
        emit("record", command_id=cid, **RECORD)
        if mode == "invalid":
            print("diagnostic on stdout", flush=True)
        if mode != "incomplete" and command["command"] == "resync":
            emit("snapshot_complete", command_id=cid, kind="dashboard")
        emit("complete", command_id=cid, status="succeeded")
        if mode == "linger":
            time.sleep(15)
        if mode == "unsuccessful-exit":
            sys.exit(1)


def rejected_scan(work, mode, cid):
    if (work / "rejected").exists():
        emit("complete", status="failed", command_id=cid)
        return
    (work / "rejected").write_text(cid)
    emit(
        "record", **RECORD
    )  # Existing unsolicited observation, flushed during the quiet period.
    wait_for(lambda: (work / "continue").exists())
    if mode == "broken-json":
        print("diagnostic on stdout", flush=True)
    elif mode == "broken-schema":
        emit("record", command_id=cid, kind="dashboard", externalId="grafana:second")
    else:
        emit("record", command_id=cid, kind="other", data={}, externalId="other:second")
    emit("snapshot_complete", command_id=cid, kind="dashboard")
    emit("complete", command_id=cid, status="succeeded")


def environment(work, mode):
    executable = work / ("seikika-connector-" + NAME)
    executable.write_text(
        "#!/bin/sh\nexec " + shlex.join([sys.executable, __file__, "child"]) + "\n"
    )
    executable.chmod(0o755)
    return {
        **clean_env(),
        "SEIKIKA_CONNECTORS_DIR": str(work),
        "SEIKIKA_STATE_DIR": str(work / "state"),
        "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES": json.dumps(
            {NAME: {"mode": mode, "work": str(work)}}
        ),
    }


def reaped(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    return False


def wait_for(check, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except (URLError, FileNotFoundError, json.JSONDecodeError):
            pass
        time.sleep(0.1)
    raise AssertionError("host did not reach the expected state before the deadline")


def report(cli):
    for mode, reason in [
        ("quiet-before-register", "timed out after 1s"),
        ("quiet-after-ack", "timed out after 1s"),
        ("linger", "timed out after 1s"),
        ("incomplete", "missing snapshot_complete for dashboard"),
        ("invalid", "invalid JSON connector frame"),
        ("unsuccessful-exit", "resync process exited"),
    ]:
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            output = work / "report.json"
            result = run(
                [cli, "report", PORTAL, "-o", "json", "--out", output],
                env={
                    **environment(work, mode),
                    "SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS": "1",
                },
            )
            assert result.returncode != 0 and reason in result.stderr.decode(), (
                result.stderr
            )
            assert not output.exists()
            assert reaped(int((work / "pid").read_text()))
            print(f"report {mode}: rejected, no output, child reaped", flush=True)


def drive(cli):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        mode = "incomplete"
        env = environment(work, mode)
        destination = work / "last-good.ndjson"
        destination.write_text("previous successful export\n")
        command = [
            cli,
            "connector",
            "drive",
            "--kinds",
            "dashboard",
            "--out",
            destination,
            "--config",
            json.dumps({"mode": mode, "work": tmp}),
            "--",
            work / ("seikika-connector-" + NAME),
        ]
        result = run(command, env=env)
        assert (
            result.returncode != 0 and b"missing snapshot_complete" in result.stderr
        ), result.stderr
        assert destination.read_text() == "previous successful export\n"
        print("drive: incomplete resync preserved the previous export", flush=True)


@contextmanager
def serve(cli, work, env):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = f"127.0.0.1:{sock.getsockname()[1]}"
    with (work / "serve.log").open("w+") as log:
        server = subprocess.Popen(
            [cli, "serve", PORTAL, "--listen", addr], stdout=log, stderr=log, env=env
        )
        try:
            yield "http://" + addr
        except BaseException:
            log.seek(0)
            print(log.read()[-3000:], file=sys.stderr)
            raise
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()


def recover(cli):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        with serve(cli, work, environment(work, "recovery")) as base:
            wait_for(lambda: (work / "started").exists())
            first_pid = int((work / "pid").read_text())
            stopped_pid, cid = wait_for(
                lambda: json.loads((work / "first-command").read_text()), 40
            )
            assert reaped(first_pid)
            status = api(base, f"/v1/commands/{cid}?wait=5")
            assert (
                status["status"] == "failed"
                and status["errors"][0]["code"] == "disconnected"
            ), status
            entity = wait_for(lambda: api(base, f"/v1/entities/dashboard:{UID}"))
            assert entity["fields"]["title"] == DATA["title"]
            assert reaped(stopped_pid)
            print(
                "serve: recovered from silent startup and closed stdout; interrupted command failed, fresh resync published",
                flush=True,
            )

            active_pid = int((work / "pid").read_text())
            refresh = f"/v1/entities/dashboard:{UID}/refresh"
            (original,) = api(base, refresh, "POST")["commands"]
            wait_for(lambda: (work / "refresh").exists())
            wait_for(lambda: reaped(active_pid), 75)
            status = api(base, f"/v1/commands/{original}")
            assert status["status"] == "timed_out", status
            wait_for(lambda: int((work / "pid").read_text()) != active_pid)

            def next_refresh():
                result = api(base, refresh, "POST")
                return result["commands"] if result.get("commands") else None

            (retried,) = wait_for(next_refresh)
            assert api(base, f"/v1/commands/{retried}?wait=5")["status"] == "succeeded"
            print(
                "serve: timed-out refresh worker reaped; replacement handled a new refresh",
                flush=True,
            )


def preserves_inventory(cli):
    for mode in ["broken-json", "broken-schema", "wrong-kind"]:
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            with serve(cli, work, environment(work, mode)) as base:
                path = f"/v1/entities/dashboard:{UID}"
                wait_for(lambda: api(base, path))
                cid = (work / "rejected").read_text()
                (work / "continue").touch()
                status = api(base, f"/v1/commands/{cid}?wait=5")
                assert (
                    status["status"] == "failed"
                    and status["errors"][0]["code"] == "disconnected"
                ), status
                assert api(base, path)["fields"]["title"] == DATA["title"]
                print(
                    f"serve {mode}: rejected session preserved the last known entity",
                    flush=True,
                )


def confinement(cli):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        env = {**environment(work, "ok"), "SEIKIKA_CONNECTOR_CONFINEMENT": "required"}
        with serve(cli, work, env) as base:

            def settled():
                ready = api(base, "/readyz")
                return (
                    ready
                    if ready["connectors"]["refused"] or (work / "pid").exists()
                    else None
                )

            ready = wait_for(settled)
            assert ready["connectors"]["confinement"] == "required"
            if ready["connectors"]["refused"]:
                assert ready["connectors"]["unconfined"] == 0
                assert not (work / "pid").exists()
                print(
                    "required confinement: kernel unavailable, readiness reports one refusal, connector never started",
                    flush=True,
                )
                return False
            else:
                assert (
                    wait_for(lambda: api(base, f"/v1/entities/dashboard:{UID}"))[
                        "fields"
                    ]["title"]
                    == DATA["title"]
                )
                assert ready["connectors"]["unconfined"] == 0
                print(
                    "required confinement: host launched a confined connector and served its entity",
                    flush=True,
                )
                return True


if __name__ == "__main__":
    if sys.argv[1:] == ["child"]:
        connector()
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument(
            "cli",
            type=Path,
            nargs="?",
            default=AREA.parents[1] / "target/debug/seikika",
        )
        parser.add_argument(
            "--require-landlock",
            action="store_true",
            help="fail if this host cannot start a confined connector",
        )
        args = parser.parse_args()
        cli = args.cli.resolve()
        if not confinement(cli) and args.require_landlock:
            sys.exit("production gate failed: a Landlock-enabled host is required")
        report(cli)
        drive(cli)
        preserves_inventory(cli)
        recover(cli)
