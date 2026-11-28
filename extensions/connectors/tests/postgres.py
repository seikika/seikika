"""Run three SDK processes and a connector-free restart against a disposable PostgreSQL 16."""

from contextlib import contextmanager
import json
from pathlib import Path
import secrets
import shlex
import shutil
import subprocess
import sys
import tempfile

from check import AREA, DATA, NAME, UID, api, clean_env, config, fixture, run, success
from lifecycle import serve, wait_for

IMAGE = "postgres:16-trixie@sha256:ce81150802644ddfac1db4da9e63be6f2a3818aa6ee98a7a28838aeea65dc37a"


@contextmanager
def database():
    password = secrets.token_hex(24)
    container = (
        success(
            run(
                [
                    "docker",
                    "run",
                    "-d",
                    "-p",
                    "127.0.0.1::5432",
                    "-e",
                    "POSTGRES_PASSWORD",
                    IMAGE,
                ],
                env={**clean_env(), "POSTGRES_PASSWORD": password},
                timeout=300,
            )
        )
        .decode()
        .strip()
    )
    try:
        wait_for(
            lambda: run(
                [
                    "docker",
                    "exec",
                    container,
                    "pg_isready",
                    "-h",
                    "127.0.0.1",
                    "-U",
                    "postgres",
                ]
            ).returncode
            == 0,
            45,
        )
        address = (
            success(run(["docker", "port", container, "5432/tcp"])).decode().strip()
        )
        assert address.startswith("127.0.0.1:")
        yield f"postgres://postgres:{password}@{address}/postgres"
    finally:
        subprocess.run(
            ["docker", "rm", "-fv", container], check=True, stdout=subprocess.DEVNULL
        )


def read_entity(base):
    entity = wait_for(lambda: api(base, f"/v1/entities/dashboard:{UID}"))
    assert entity["fields"]["title"] == DATA["title"]
    return entity["id"]


def main(cli):
    with tempfile.TemporaryDirectory() as tmp, database() as db, fixture() as url:
        work = Path(tmp)
        go = work / "dashboard-go"
        success(
            run(
                ["go", "build", "-o", go, "./cmd/grafana-dashboards"],
                cwd=AREA / "go",
                timeout=300,
            )
        )
        programs = {
            "Python": [sys.executable, AREA / "python/grafana_dashboards.py"],
            "TypeScript/Node": [
                shutil.which("node"),
                AREA / "node/grafana-dashboards.mts",
            ],
            "Go": [go],
        }
        env = {
            **clean_env(),
            "SEIKIKA_CONNECTORS_DIR": tmp,
            "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES": json.dumps(
                {NAME: json.loads(config(url))}
            ),
            "DATABASE_URL": db,
        }
        for label, program in programs.items():
            launcher = work / ("seikika-connector-" + NAME)
            launcher.write_text(
                "#!/bin/sh\nexec " + shlex.join(map(str, program)) + "\n"
            )
            launcher.chmod(0o755)
            host = {**env, "SEIKIKA_STATE_DIR": str(work / label.split("/")[0])}
            with serve(cli, work, host) as base:
                assert read_entity(base) == f"dashboard:{UID}"

                def refresh():
                    result = api(base, f"/v1/entities/dashboard:{UID}/refresh", "POST")
                    return result.get("commands")

                (command,) = wait_for(refresh)
                status = api(base, f"/v1/commands/{command}?wait=5")
                assert (
                    status["status"] == "succeeded" and status["counts"]["records"] == 1
                ), status
                print(
                    f"{label}: PostgreSQL-backed entity and scoped refresh passed",
                    flush=True,
                )
        with serve(
            cli,
            work,
            {
                **env,
                "SEIKIKA_CONNECTORS": "off",
                "SEIKIKA_STATE_DIR": str(work / "restart"),
            },
        ) as base:
            assert read_entity(base) == f"dashboard:{UID}"
            print(
                "PostgreSQL: persisted entity served after restart with a fresh state directory and all connectors off",
                flush=True,
            )


if __name__ == "__main__":
    main(
        Path(
            sys.argv[1]
            if len(sys.argv) > 1
            else AREA.parents[1] / "target/debug/seikika"
        ).resolve()
    )
