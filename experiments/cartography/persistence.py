"""Check grant removal and restart on a private, disposable PostgreSQL and loopback API."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlencode

import yaml

from fixtures import ROOT, inputs, setup

POD = "pod:demo/shop-0/api"
GRANT = "binding:demo/shop-0/grant -> role:demo/shop-0/config"


def run(root, *args):
    return subprocess.check_output(args, cwd=root, text=True, timeout=60)


@contextmanager
def postgres(root):
    # initdb owns a private directory. No TCP listener and no connection to a user cluster.
    data = root / "database"
    run(
        root,
        "initdb",
        "-D",
        data,
        "-U",
        "trial",
        "--auth-local=trust",
        "--auth-host=reject",
        "--no-locale",
        "-E",
        "UTF8",
    )
    with (data / "postgresql.conf").open("a") as file:
        file.write(f"\nlisten_addresses = ''\nunix_socket_directories = '{root}'\n")
    run(root, "pg_ctl", "-D", data, "-l", root / "postgres.log", "-w", "start")
    try:
        yield "postgresql://trial@localhost/postgres?" + urlencode({"host": str(root)})
    finally:
        run(root, "pg_ctl", "-D", data, "-m", "fast", "-w", "stop")


def source(root):
    scope, raw, owners = inputs(4)["kubernetes"]
    setup(root, {"kubernetes": (scope, raw, owners)})
    path = root / "kubernetes-plan.json"
    plan = json.loads(path.read_text())
    plan["scopes"][scope]["minimum"]["RoleBinding"] = 3
    path.write_text(json.dumps(plan))
    # Use an executable v1 connector, with the reviewed SDK vendored beside it.
    shared = root / "cloud-inventory"
    shutil.copyfile(
        ROOT / "extensions/connectors/python/seikika_connector.py",
        shared / "seikika_connector.py",
    )
    executable = shared / "stdio.py"
    executable.write_text(f"#!{sys.executable} -B\n" + executable.read_text())
    executable.chmod(0o700)
    fragment = root / "cloud-kubernetes/fragments/connector.yaml"
    doc = yaml.safe_load(fragment.read_text())
    connector = doc["connectors"][0]
    connector.update(
        package=str(executable),
        freshness={k: "2s" for k in connector["records"]},
        config=dict(
            adapter=str(root / "cloud-kubernetes/collect.py"),
            plan=str(path),
            snapshot=str(root / "kubernetes.json"),
            records=connector["records"],
        ),
    )
    fragment.write_text(yaml.safe_dump(doc, sort_keys=False))
    run(root, "seikika", "validate", ".")
    return raw


@contextmanager
def serve(root, db):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{probe.getsockname()[1]}"
    env = dict(
        os.environ,
        SEIKIKA_STATE_DIR=str(root / "state"),
        SEIKIKA_AUTH_MODE="dev",
        SEIKIKA_DERIVATION="verify",
    )
    with (
        (root / "server.log").open("w") as log,
        subprocess.Popen(
            ["seikika", "serve", ".", "--database-url", db, "--listen", address],
            env=env,
            cwd=root,
            stdout=log,
            stderr=log,
        ) as child,
    ):
        try:

            def wait_for(readers):
                deadline = time.monotonic() + 45
                while time.monotonic() < deadline:
                    if child.poll() is not None:
                        raise RuntimeError(
                            "server exited before the expected observation"
                        )
                    result = subprocess.run(
                        [
                            "seikika",
                            "get",
                            POD,
                            "-o",
                            "json",
                            "--as",
                            "user:trial",
                            "--url",
                            "http://" + address,
                        ],
                        cwd=root,
                        text=True,
                        capture_output=True,
                        timeout=10,
                    )
                    if result.returncode == 0:
                        actual = json.loads(result.stdout)["fields"].get("readers")
                        if actual == readers:
                            return actual
                    time.sleep(0.3)
                raise TimeoutError("expected grant state was not published")

            yield wait_for
        finally:
            child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()


def exercise(root):
    raw = source(root)

    def replace():
        tmp = root / "new.json"
        tmp.write_text(
            json.dumps(
                dict(provider="kubernetes", observed=time.time(), scopes={"demo": raw})
            )
        )
        tmp.replace(root / "kubernetes.json")

    with postgres(root) as db:
        with serve(root, db) as read:
            before = read([GRANT])
            binding = raw["RoleBinding"].pop(0)
            replace()
            after = read([])
        # Assert deletion in the store while the API is stopped, before another sync.
        keys = run(
            root,
            "psql",
            "-XAt",
            db,
            "-c",
            "SELECT external_id FROM seikika.raw_records WHERE connector='cloud-kubernetes' AND kind='binding' ORDER BY 1",
        ).splitlines()
        if keys != [f"binding:demo/shop-{i}/grant" for i in (1, 2, 3)]:
            raise ValueError(
                "the durable input store did not remove exactly one binding"
            )
        with serve(root, db) as read:
            restarted = read([])
            raw["RoleBinding"].append(binding)
            replace()
            restored = read([GRANT])
        return dict(
            postgres=run(root, "postgres", "--version").strip(),
            pod=POD,
            before=before,
            after=after,
            persistedBindings=keys,
            restarted=restarted,
            restored=restored,
        )


if __name__ == "__main__":
    # Ignore inherited libpq service, network and authentication overrides.
    for key in list(os.environ):
        if key.startswith("PG"):
            del os.environ[key]
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(exercise(Path(tmp)), indent=2))
