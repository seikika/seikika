"""Run the same wire, CLI and served-portal checks for all three SDK examples."""

import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

AREA = Path(__file__).resolve().parents[1]
PORTAL = AREA / "examples/grafana"
NAME = "grafana-dashboards"
UID = "seikika-runtime"
DATA = {"uid": UID, "title": "Seikika runtime"}
RECORD = {"kind": "dashboard", "externalId": f"grafana:{UID}", "data": DATA}
MAX_FRAME = 8 * 1024 * 1024
CASES = json.loads((AREA / "tests/cases.json").read_text())


@contextmanager
def fixture():
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == f"/api/dashboards/uid/{UID}":
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps({"dashboard": DATA}).encode())
            elif self.path == "/api/dashboards/uid/oversize":
                self.send_response(200)
                self.end_headers()
                self.wfile.write(
                    json.dumps(
                        {"dashboard": {"uid": "oversize", "title": "x" * MAX_FRAME}}
                    ).encode()
                )
            else:
                self.send_error(503 if "unavailable" in self.path else 404)

        def log_message(self, *_):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as httpd:
        thread = threading.Thread(target=httpd.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{httpd.server_port}"
        finally:
            httpd.shutdown()
            thread.join()


def run(argv, timeout=45, **kwargs):
    return subprocess.run(argv, capture_output=True, timeout=timeout, **kwargs)


def success(result):
    assert result.returncode == 0, (
        result.args,
        result.stdout[-3000:],
        result.stderr[-3000:],
    )
    return result.stdout


def config(url, uid=UID):
    return json.dumps({"url": url, "uid": uid})


def clean_env():
    # These checks only need the toolchain and loopback services.
    return {
        k: os.environ[k]
        for k in ("PATH", "LANG", "SYSTEMROOT", "TMPDIR")
        if k in os.environ
    }


def raw(program, cfg, frames, **env):
    return run(
        program,
        env={**clean_env(), "SEIKIKA_CONNECTOR_CONFIG": cfg, **env},
        input=frames,
    )


def line(obj):
    return json.dumps(obj, ensure_ascii=False).encode() + b"\n"


def messages(output):
    return [json.loads(item) for item in output.splitlines()]


def protocol(program, cfg):
    for version in ("v1", "v2", ""):
        result = run(
            program,
            env={
                **clean_env(),
                "SEIKIKA_CONNECTOR_CONFIG": cfg,
                "SEIKIKA_CONNECTOR_PROTOCOL": version,
            },
            input=b"",
        )
        if version == "v1":
            assert messages(success(result))[0]["type"] == "register"
        else:
            assert result.returncode != 0 and not result.stdout and result.stderr
    frames = [
        b"invalid-json\n",
        b'{"garbled":"\xff"}\n',
        b"null\n",
        line({"type": "command"}),
        line({"type": "hello", "version": 2}),
    ]
    for n, case in enumerate(CASES):
        frames.append(
            line(
                {
                    "type": "command",
                    "command_id": f"cmd_{n}",
                    "priority": "interactive",
                    "deadline": "2099-01-01T00:00:00Z",
                    **case["command"],
                }
            )
        )
    result = raw(program, cfg, b"".join(frames).replace(b"\n", b"\r\n"))
    output = iter(messages(success(result)))
    reg = next(output)
    assert reg["type"] == "register" and reg["connector"] == NAME and reg["instance"]
    assert reg["capabilities"] == {
        "resync": ["dashboard"],
        "refresh": {"dashboard": ["external_ids"]},
        "max_concurrency": 1,
    }
    for n, case in enumerate(CASES):
        if case.get("silent"):
            continue
        command_id = f"cmd_{n}"
        types = ["ack", *case.get("events", []), "complete"]
        batch = [next(output) for _ in types]
        assert [m["type"] for m in batch] == types, (case["name"], batch)
        assert all(m["command_id"] == command_id for m in batch), batch
        for m in batch[1:-1]:
            assert m["kind"] == "dashboard"
            if m["type"] == "record":
                assert all(m[k] == v for k, v in RECORD.items()), m
            if m["type"] == "not_found":
                assert m["externalId"] == "missing:雪", m
        end = batch[-1]
        assert end["counts"] == {
            "records": types.count("record"),
            "not_found": types.count("not_found"),
        }
        if "error" in case:
            assert (
                end["status"] == "failed" and end["errors"][0]["code"] == case["error"]
            ), end
        else:
            assert end["status"] == "succeeded", end
    assert list(output) == []
    assert result.stderr, "malformed input should produce a diagnostic"
    for previous in ("report", "drive_resync"):
        legacy = line(
            {
                "type": "command",
                "command_id": previous,
                "command": "resync",
                "kinds": ["dashboard"],
            }
        )
        end = messages(success(raw(program, cfg, legacy)))[-1]
        assert end["status"] == "succeeded" and end["command_id"] == previous
    for data in (b"x" * (MAX_FRAME + 1) + b"\n", b'{"type":'):
        invalid = raw(program, cfg, data)
        assert invalid.returncode != 0 and len(messages(invalid.stdout)) == 1, (
            invalid.returncode
        )
    assert len(messages(success(raw(program, cfg, b" " * MAX_FRAME + b"\n")))) == 1


def multi_kind(program):
    def exchange(verb, **fields):
        return line(
            {
                "type": "command",
                "command_id": "cmd_multi",
                "command": verb,
                "priority": "background",
                "deadline": "2099-01-01T00:00:00Z",
                **fields,
            }
        )

    batch = exchange("resync", kinds=["empty", "empty", "broken"])
    batch += exchange("refresh", kind="empty", external_ids=["item:first"])
    result = raw(program, "{}", batch, PYTHONPATH=str(AREA / "python"))
    reg, ack, snap, record, failure, next_ack, unsupported = messages(success(result))
    assert reg["capabilities"] == {
        "resync": ["broken", "empty"],
        "refresh": {},
        "max_concurrency": 1,
    }
    assert ack["type"] == next_ack["type"] == "ack"
    assert snap["type"] == "snapshot_complete" and snap["kind"] == "empty"
    assert record["type"] == "record" and record["kind"] == "broken"
    assert failure["type"] == "complete" and failure["status"] == "failed"
    assert (
        failure["counts"]["records"] == 1 and failure["errors"][0]["code"] == "source"
    )
    assert b"private diagnostic" not in result.stdout + result.stderr
    assert (
        unsupported["status"] == "failed"
        and unsupported["errors"][0]["code"] == "unsupported"
    )


def upstream_errors(program, url):
    command = line(
        {
            "type": "command",
            "command_id": "cmd_read",
            "command": "resync",
            "kinds": ["dashboard"],
        }
    )
    missing = messages(success(raw(program, config(url, "absent"), command)))
    assert [m["type"] for m in missing] == [
        "register",
        "ack",
        "snapshot_complete",
        "complete",
    ]
    assert (
        missing[-1]["status"] == "succeeded" and missing[-1]["counts"]["records"] == 0
    )
    oversized = messages(success(raw(program, config(url, "oversize"), command)))
    assert [m["type"] for m in oversized] == ["register", "ack", "complete"]
    assert (
        oversized[-1]["status"] == "failed"
        and oversized[-1]["errors"][0]["code"] == "limit"
    )
    failure = messages(success(raw(program, config(url, "unavailable"), command)))
    assert [m["type"] for m in failure] == ["register", "ack", "complete"]
    assert failure[-1]["status"] == "failed"
    (detail,) = failure[-1]["errors"]
    assert (
        detail["code"] == "upstream"
        and isinstance(detail["message"], str)
        and detail["message"]
    )


def api(base, path, method="GET"):
    request = Request(base + path, method=method, headers={"x-seikika-user": "reader"})
    with urlopen(request, timeout=15) as response:
        return json.load(response)


def served(cli, program, cfg, work, legacy_host):
    executable = work / f"seikika-connector-{NAME}"
    expected = "" if legacy_host else "v1"
    executable.write_text(
        f'#!/bin/sh\n[ "${{SEIKIKA_CONNECTOR_PROTOCOL-}}" = "{expected}" ] || exit 2\nexec '
        + shlex.join(map(str, program))
        + "\n"
    )
    executable.chmod(0o755)
    env = {
        **clean_env(),
        "SEIKIKA_CONNECTORS_DIR": str(work),
        "SEIKIKA_STATE_DIR": str(work / "state"),
        "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES": json.dumps({NAME: json.loads(cfg)}),
    }
    report_dir = work / "report"
    success(run([cli, "report", PORTAL, "-o", "web", "--out", report_dir], env=env))
    report = json.loads((report_dir / "report.json").read_text())
    assert report["catalog"]["Dashboard"] == [f"dashboard:{UID}"], report["catalog"]
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = f"127.0.0.1:{sock.getsockname()[1]}"
    with (work / "serve.log").open("w+") as log:
        server = subprocess.Popen(
            [cli, "serve", PORTAL, "--listen", addr], env=env, stdout=log, stderr=log
        )
        try:
            base = "http://" + addr
            entity_path = f"/v1/entities/dashboard:{UID}"
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline and server.poll() is None:
                try:
                    entity = api(base, entity_path)
                    break
                except URLError:
                    time.sleep(0.1)
            else:
                log.seek(0)
                raise RuntimeError("entity did not appear: " + log.read()[-3000:])
            assert entity["fields"]["title"] == DATA["title"], entity
            for body, code, problem in [
                (b"{bad", 400, "bad-json"),
                (line({"type": "unknown"}), 422, "invalid-messages"),
            ]:
                req = Request(
                    base + "/v1/ingest",
                    method="POST",
                    data=body,
                    headers={"x-seikika-connector": NAME},
                )
                try:
                    with urlopen(req, timeout=5):
                        raise AssertionError("host accepted an invalid ingest message")
                except HTTPError as exc:
                    assert exc.code == code and json.load(exc)["code"] == problem
            refresh = api(base, entity_path + "/refresh", "POST")
            (command,) = refresh["commands"]
            status = api(base, f"/v1/commands/{command}?wait=10")
            assert (
                status["id"] == command
                and status["status"] == "succeeded"
                and status["snapshot"]
            ), status
            assert status["counts"] == {"records": 1, "not_found": 0}, status
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()


def report_correlation(cli):
    # One connector can emit unsolicited observations as well as command results.
    # Only the report command owns tagged observations in this offline run.
    def record(uid, **extra):
        return {
            "type": "record",
            "kind": "dashboard",
            "externalId": f"grafana:{uid}",
            "data": {"uid": uid, "title": uid},
            **extra,
        }

    events = [
        {
            "type": "register",
            "connector": NAME,
            "version": "1",
            "instance": "test",
            "capabilities": {"resync": ["dashboard"]},
        },
        record("foreign", command_id="cmd_other"),
        {"type": "complete", "command_id": "cmd_other", "status": "failed"},
        record("unsolicited"),
        record("expected", command_id="cmd_report"),
        {
            "type": "delete",
            "command_id": "cmd_other",
            "kind": "dashboard",
            "externalId": "grafana:expected",
        },
        {"type": "snapshot_complete", "command_id": "cmd_report", "kind": "dashboard"},
        {"type": "complete", "command_id": "cmd_report", "status": "succeeded"},
    ]
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        executable = work / f"seikika-connector-{NAME}"
        executable.write_text(
            "#!/bin/sh\n"
            + "echo "
            + shlex.quote(json.dumps(events[0]))
            + "\nread -r command\ncat <<'FRAMES'\n"
            + "".join(json.dumps(m) + "\n" for m in events[1:])
            + "FRAMES\n"
        )
        executable.chmod(0o755)
        env = {
            **clean_env(),
            "SEIKIKA_CONNECTORS_DIR": directory,
            "SEIKIKA_STATE_DIR": str(work / "state"),
        }
        success(
            run([cli, "report", PORTAL, "-o", "web", "--out", work / "report"], env=env)
        )
        report = json.loads((work / "report/report.json").read_text())
        assert set(report["catalog"]["Dashboard"]) == {
            "dashboard:unsolicited",
            "dashboard:expected",
        }
    print("Offline report correlated records, deletes and completion", flush=True)


def grafana_checks(cli, program, language, url, grafana_url, work, legacy_host):
    protocol(program, config(url))
    if not legacy_host:
        empty = success(
            run(
                [
                    cli,
                    "connector",
                    "test",
                    "--name",
                    NAME,
                    "--portal",
                    PORTAL,
                    "--config",
                    config(url, "missing"),
                    "--",
                    *program,
                ],
                env=clean_env(),
            )
        )
        assert (
            b"scoped refresh without a sample record" in empty and b"0 failed" in empty
        ), empty
        print(f"{language}: empty inventory and missing-ID refresh passed", flush=True)
    upstream_errors(program, url)
    print(
        f"{language}: {len(CASES)} command vectors, framing boundaries, HTTP 404/503 passed",
        flush=True,
    )
    env = clean_env()
    if not legacy_host:
        env["SEIKIKA_CONNECTOR_PROTOCOL"] = "parent-value"
    for label, backend in [
        ("HTTP fixture", url),
        ("Grafana container", grafana_url),
    ]:
        if backend is None:
            continue
        cfg = config(backend)
        test = success(
            run(
                [
                    cli,
                    "connector",
                    "test",
                    "--name",
                    NAME,
                    "--portal",
                    PORTAL,
                    "--config",
                    cfg,
                    "--",
                    *program,
                ],
                env=env,
            )
        )
        drive = success(
            run(
                [
                    cli,
                    "connector",
                    "drive",
                    "--kinds",
                    "dashboard",
                    "--config",
                    cfg,
                    "--",
                    *program,
                ],
                env=env,
            )
        )
        assert messages(drive) == [RECORD], drive
        with tempfile.TemporaryDirectory(dir=work) as instance:
            served(cli, program, cfg, Path(instance), legacy_host)
        print(
            f"{language} / {label}: {test.decode().strip().splitlines()[-1]}, drive record, offline report, served entity and refresh passed",
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--seikika", type=Path, default=AREA.parents[1] / "target/debug/seikika"
    )
    parser.add_argument(
        "--grafana-url",
        help="also verify against the locally provisioned seikika-runtime dashboard",
    )
    parser.add_argument(
        "--candidate",
        type=Path,
        metavar="EXECUTABLE",
        help="check another executable that implements the Grafana dashboard SDK profile",
    )
    parser.add_argument(
        "--legacy-host",
        action="store_true",
        help="expect the older host to launch the connector without a version selector",
    )
    args = parser.parse_args()
    if args.grafana_url and urlsplit(args.grafana_url).hostname not in (
        "localhost",
        "127.0.0.1",
        "::1",
    ):
        parser.error("--grafana-url must point to a local fixture")
    cli = args.seikika.resolve()
    success(run([cli, "validate", PORTAL], env=clean_env()))
    if not args.legacy_host:
        report_correlation(cli)
    if args.candidate is not None:
        program = [args.candidate.resolve()]
        with tempfile.TemporaryDirectory() as directory, fixture() as url:
            grafana_checks(
                cli,
                program,
                "Candidate",
                url,
                args.grafana_url,
                Path(directory),
                args.legacy_host,
            )
        return
    success(
        run(
            [sys.executable, AREA / "tests/test_gitlab.py"],
            env={**clean_env(), "PYTHONPATH": str(AREA / "python")},
        )
    )
    print(
        "GitLab pagination, missing page, page limit and membership unit tests passed",
        flush=True,
    )
    scaffold = AREA.parents[1] / "examples/connector-scaffold/portal"
    for name, program in [
        ("First Python connector", [sys.executable, AREA / "examples/first.py"]),
        ("Raw Perl connector", ["perl", AREA / "examples/raw/connector.pl"]),
    ]:
        cmd = [
            cli,
            "connector",
            "test",
            "--name",
            "example",
            "--portal",
            scaffold,
            "--",
            *program,
        ]
        result = success(
            run(cmd, env={**clean_env(), "PYTHONPATH": str(AREA / "python")})
        )
        print(f"{name}: {result.decode().strip().splitlines()[-1]}", flush=True)
    with tempfile.TemporaryDirectory() as directory, fixture() as url:
        work = Path(directory)
        go_app = work / "grafana-go"
        success(
            run(
                ["go", "build", "-o", go_app, "./cmd/grafana-dashboards"],
                cwd=AREA / "go",
                timeout=300,
            )
        )
        sources = AREA / "tests/sources"
        go_catalog = work / "catalog-go"
        success(
            run(
                ["go", "build", "-o", go_catalog, sources / "catalog.go"],
                cwd=AREA / "go",
                timeout=300,
            )
        )
        for language, (program, catalog) in {
            "Python": (
                [sys.executable, AREA / "python/grafana_dashboards.py"],
                [sys.executable, sources / "catalog.py"],
            ),
            "TypeScript/Node": (
                [shutil.which("node"), AREA / "node/grafana-dashboards.mts"],
                [shutil.which("node"), sources / "catalog.mjs"],
            ),
            "Go": ([go_app], [go_catalog]),
        }.items():
            multi_kind(catalog)
            print(f"{language}: multi-kind partial failure passed", flush=True)
            grafana_checks(
                cli, program, language, url, args.grafana_url, work, args.legacy_host
            )


if __name__ == "__main__":
    main()
