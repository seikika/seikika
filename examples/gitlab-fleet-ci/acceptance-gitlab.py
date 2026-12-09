"""Exercise the operator lifecycle on a disposable local GitLab CE harness."""

from datetime import date, timedelta
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
import uuid

from preview import NoRedirect

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = Path(os.environ.get("SEIKIKA_BIN_DIR", ROOT / "target/debug")).resolve()
OPENER = urllib.request.build_opener(NoRedirect())


def main():
    # Use only the project's disposable loopback harness for administrative writes.
    settings = subprocess.check_output(
        [ROOT / "scripts/gitlab/harness.sh", "env"], text=True
    )
    settings = Path(settings.strip()).read_text()
    harness = dict(line.split("=", 1) for line in settings.splitlines())
    url = harness["GITLAB_URL"]
    if not url.startswith("http://127.0.0.1:"):
        raise ValueError("expected a loopback GitLab harness")

    def gl(path, data=None, method=None):
        request = urllib.request.Request(
            url + "/api/v4" + path,
            method=method,
            data=json.dumps(data).encode() if data is not None else None,
            headers={
                "PRIVATE-TOKEN": harness["GITLAB_ROOT_TOKEN"],
                "Content-Type": "application/json",
            },
        )
        try:
            with OPENER.open(request, timeout=60) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            raise RuntimeError(
                f"GitLab {path}: HTTP {error.code}: {error.read(512).decode()}"
            ) from error

    name = "fleet-" + uuid.uuid4().hex[:12]
    group = gl("/groups", {"name": name, "path": name})["id"]
    sub = gl("/groups", {"name": "platform", "path": "platform", "parent_id": group})[
        "id"
    ]

    def project(label, namespace):
        return gl(
            "/projects",
            {"name": label, "namespace_id": namespace, "visibility": "private"},
        )["id"]

    clean, broken, empty = (
        project("clean", group),
        project("broken", sub),
        project("empty", sub),
    )
    good = "test:\n  script: echo checked\n"

    def commit(pid, actions):
        return gl(
            f"/projects/{pid}/repository/commits",
            {
                "branch": "main",
                "commit_message": "Audit example [skip ci]",
                "actions": actions,
            },
        )["id"]

    def file(path, content, action="create"):
        return {"action": action, "file_path": path, "content": content}

    clean_revision = commit(
        clean,
        [
            file(".gitlab-ci.yml", "include:\n  - local: ci/jobs.yml\n"),
            file("ci/jobs.yml", good),
        ],
    )
    original = commit(broken, [file(".gitlab-ci.yml", "test:\n  script: 42\n")])
    credential = gl(
        f"/groups/{group}/access_tokens",
        {
            "name": "audit",
            "scopes": ["read_api"],
            "access_level": 30,
            "expires_at": (date.today() + timedelta(days=2)).isoformat(),
        },
    )["token"]
    contributor = gl(
        f"/projects/{broken}/access_tokens",
        {
            "name": "preview",
            "scopes": ["api"],
            "access_level": 30,
            "expires_at": (date.today() + timedelta(days=2)).isoformat(),
        },
    )["token"]
    env = {
        **os.environ,
        "GITLAB_URL": url,
        "GITLAB_GROUP": name,
        "GITLAB_TOKEN": credential,
        "SEIKIKA_CONNECTORS_DIR": str(BIN),
        "PATH": str(BIN) + os.pathsep + os.environ["PATH"],
    }

    # GitLab grants a new access token's bot user its project access asynchronously, so the
    # first report could list no projects. Wait until the audit token sees all three.
    visible = set()
    for _ in range(120):
        listing = urllib.request.Request(
            f"{url}/api/v4/groups/{group}/projects?include_subgroups=true&per_page=100",
            headers={"PRIVATE-TOKEN": credential},
        )
        try:
            with OPENER.open(listing, timeout=30) as response:
                visible = {p["id"] for p in json.load(response)}
        except urllib.error.HTTPError:
            visible = set()
        if {clean, broken, empty} <= visible:
            break
        time.sleep(1)
    else:
        raise RuntimeError(
            f"the audit token sees projects {sorted(visible)}, not all three"
        )

    with tempfile.TemporaryDirectory() as temporary:
        temp = Path(temporary)
        env["SEIKIKA_STATE_DIR"] = str(temp / "state")
        report = Path(os.environ.get("EXAMPLE_REPORT_OUT", temp / "report")).resolve()

        def snapshot(manifest=HERE, destination=None):
            destination = destination or report
            subprocess.run(
                [
                    BIN / "seikika",
                    "report",
                    manifest,
                    "-o",
                    "web",
                    "--out",
                    destination,
                ],
                env=env,
                check=True,
            )
            return json.loads((destination / "report.json").read_text())

        def check(snapshot, broken_status):
            scores = snapshot["scores"]["ci-config"]
            actual = {
                key: value["rules"]["valid-config"] for key, value in scores.items()
            }
            expected = {
                f"project:{clean}": "pass",
                f"project:{broken}": broken_status,
                f"project:{empty}": "unknown",
            }
            assert actual == expected, (actual, snapshot.get("entities"))
            assert snapshot["campaigns"]["validate-ci"]["meeting"] == list(
                expected.values()
            ).count("pass")

        first = snapshot()
        check(first, "fail")
        shutil.copy(report / "report.json", report / "before.json")
        fields = first["entities"][f"project:{broken}"]["fields"]
        assert fields["revision"] == original and fields["diagnostics"], fields
        print("Before adoption: one pass, one failure, one unknown.", flush=True)
        working = temp / ".gitlab-ci.yml"
        working.write_text(good)
        subprocess.run(
            [
                sys.executable,
                HERE / "preview.py",
                str(broken),
                working,
                "--out",
                temp / "preview",
            ],
            env={**env, "GITLAB_TOKEN": contributor},
            check=True,
        )
        proposed = json.loads((temp / "preview/report.json").read_text())
        assert (
            proposed["scores"]["ci-config"][f"project:{broken}"]["rules"][
                "valid-config"
            ]
            == "pass"
        )
        parent = temp / "operator"
        shutil.copytree(HERE, parent)
        shutil.copy(temp / "preview/report.json", parent / "proposal.json")
        with (parent / "seikika.yaml").open("a") as manifest:
            manifest.write(f"""
federation:
  reportSources:
    proposed: {{title: Project working copy, path: proposal.json, public: true}}
  catalogAliases:
    - {{source: [proposed], kind: Project, from: 'project:{broken}', to: 'project:{broken}'}}
""")
        combined = snapshot(parent)
        check(combined, "fail")
        shutil.copy(report / "report.json", report / "proposal-and-central.json")
        child = next(item for item in combined["children"] if item["key"] == "proposed")
        assert (
            child["report"]["scores"]["ci-config"][f"project:{broken}"]["rules"][
                "valid-config"
            ]
            == "pass"
        )
        revision = commit(broken, [file(".gitlab-ci.yml", good, "update")])
        final = snapshot()
        check(final, "pass")
        assert (
            final["entities"][f"project:{broken}"]["fields"]["revision"]
            == revision
            != original
        )
        print(
            "After remediation: two pass, one unknown. The repaired project's ID stayed stable.",
            flush=True,
        )

        # Provisioning owns the roster. The audit token independently enumerates projects.
        pins = {f"project:{clean}": clean_revision, f"project:{broken}": revision}
        enrolled = {**pins, f"project:{empty}": None}

        def verify_coverage(folder, label, projects, expected, status):
            roster = folder / f"{label}-roster.json"
            roster.write_text(
                json.dumps({"portal": "gitlab-fleet", "projects": projects})
            )
            gate = subprocess.run(
                [sys.executable, HERE / "coverage.py", roster, folder / "report.json"],
                capture_output=True,
                text=True,
            )
            if gate.returncode != status:
                raise RuntimeError(
                    f"expected coverage exit {status}: {gate.stderr or gate.stdout}"
                )
            rows = json.loads(gate.stdout)["subjects"]
            assert {pid: row["outcome"] for pid, row in rows.items()} == expected
            (folder / f"{label}-verdict.json").write_text(gate.stdout)

        passes = dict.fromkeys(pins, "pass")
        verify_coverage(
            report,
            "provisioned",
            enrolled,
            {**passes, f"project:{empty}": "unknown"},
            1,
        )

        # Verify served data through the same report endpoint a portal reader uses.
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            address = f"127.0.0.1:{listener.getsockname()[1]}"
        request = urllib.request.Request(
            f"http://{address}/v1/views/report", headers={"x-seikika-user": "operator"}
        )
        server = subprocess.Popen(
            [BIN / "seikika", "serve", HERE, "--listen", address], env=env
        )
        try:
            for _ in range(60):
                if server.poll() is not None:
                    raise RuntimeError("portal stopped during startup")
                try:
                    with OPENER.open(request, timeout=3) as response:
                        live = json.load(response)
                    if len(live.get("scores", {}).get("ci-config", {})) == 3:
                        check(live, "pass")
                        (report / "served.json").write_text(json.dumps(live) + "\n")
                        print("Served portal matches the static report.")
                        break
                except OSError:
                    pass
                time.sleep(1)
            else:
                raise RuntimeError("served report did not converge")
        finally:
            server.terminate()
            server.wait(timeout=20)

        # Archive only the disposable empty project created by this run.
        gl(f"/projects/{empty}/archive", method="POST")
        archived = report / "after-archive"
        snapshot(destination=archived)
        verify_coverage(
            archived, "original", enrolled, {**passes, f"project:{empty}": "missing"}, 1
        )
        verify_coverage(archived, "successor", pins, passes, 0)
        print(
            "The same two-project report blocked on the original roster and passed after retirement."
        )


if __name__ == "__main__":
    main()
