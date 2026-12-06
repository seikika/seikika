"""The gitlab connector against a real GitLab: seed a fleet into a disposable GitLab CE group, let
its pipelines run and keep their lint artifacts, read the group with a read_api group token, and
check that the connector's records are the committed fixtures, and the report the same levels.

Each fleet project's `.fleet.json` says what GitLab should answer: its status (read, empty, or
closed to the token), and its latest default-branch pipeline's jobs, their `allow_failure`,
status and artifacts. The seeded jobs replay the committed artifacts (`.fleet-seed/`) instead of
installing Node and the linters on the runner, and fail when the fixture's job failed: this checks
GitLab's side (listing, tree and raw files, pipelines, jobs, artifacts, revisions, access), not
the linters, which tools/regen-evidence.mts runs. A stale project gets a later `[skip ci]` commit.

    scripts/gitlab/harness.sh up
    python3 examples/frontend-lint-fleet/acceptance-gitlab.py [--fleet example|package]
"""

import argparse
import base64
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from datetime import UTC, datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = Path(os.environ.get("SEIKIKA_BIN_DIR", ROOT / "target/debug")).resolve()
PACKAGE = ROOT / "packages/frontend-lint"

# name: (fleet directory, portal directory, the fleet's top-level group, the fixtures' web origin)
FLEETS = {
    "example": (HERE / "fleet", HERE, "acme"),
    "package": (PACKAGE / "tests/fleet", PACKAGE / "tests", "t"),
}
# The fake GitLab API (crates/seikika-connector-gitlab/tests/fleet_fixtures.rs) serves this origin.
FIXTURE_ORIGIN = "https://gitlab.example.com"
HEAD, PREVIOUS = "a" * 40, "b" * 40


class GitLab:
    def __init__(self, url, token):
        self.url, self.token = url, token

    def __call__(self, path, data=None, method=None):
        request = urllib.request.Request(
            self.url + "/api/v4" + path,
            method=method,
            data=json.dumps(data).encode() if data is not None else None,
            headers={"PRIVATE-TOKEN": self.token, "Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            raise RuntimeError(
                f"GitLab {path}: HTTP {error.code}: {error.read(512).decode()}"
            ) from error


def fleet_projects(fleet):
    """Each project's path (from its directory), directory and `.fleet.json`."""
    found = []
    for meta_file in fleet.rglob(".fleet.json"):
        meta = json.loads(meta_file.read_text())
        path = meta_file.parent.relative_to(fleet).as_posix()
        found.append((path, meta_file.parent, meta))
    return sorted(found, key=lambda p: p[2]["id"])


def seed_ci(path, pipeline):
    """A CI file whose jobs keep the committed artifacts and end as the fixture's jobs did."""
    jobs = []
    for job in pipeline["jobs"]:
        script = []
        for artifact in job["artifacts"]:
            seed = f".fleet-seed/{job['name']}/{artifact}"
            script += [
                f'mkdir -p "$(dirname {artifact})"',
                f'sed "s#/builds/{path}/#$CI_PROJECT_DIR/#g" {seed} > {artifact}',
            ]
        if job["status"] == "failed":
            script.append("exit 1")
        lines = [
            f"{job['name']}:",
            "  stage: test",
            f"  allow_failure: {'true' if job['allowFailure'] else 'false'}",
            "  script:",
            *(f"    - {json.dumps(s)}" for s in script or ["true"]),
        ]
        if job["artifacts"]:
            lines += ["  artifacts:", "    when: always", "    paths:"]
            lines += [f"      - {a}" for a in job["artifacts"]]
        jobs.append("\n".join(lines))
    return "\n".join(jobs) + "\n"


def seed(gl, fleet, top, live_top):
    """Create the fleet under `live_top`; returns {fleet path: (fleet id, live id)}."""
    groups = {top: gl("/groups", {"name": live_top, "path": live_top})["id"]}

    def group_for(path):
        parts = path.split("/")[:-1]
        for i in range(2, len(parts) + 1):
            key = "/".join(parts[:i])
            if key not in groups:
                groups[key] = gl(
                    "/groups",
                    {
                        "name": parts[i - 1],
                        "path": parts[i - 1],
                        "parent_id": groups["/".join(parts[: i - 1])],
                    },
                )["id"]
        return groups["/".join(parts)]

    ids, running = {}, {}
    for path, src, meta in fleet_projects(fleet):
        pipeline = meta.get("pipeline")
        project = gl(
            "/projects",
            {
                "name": path.rsplit("/", 1)[1],
                "namespace_id": group_for(path),
                "visibility": "private",
                # A project with no pipeline names a CI file it does not have, and Auto DevOps
                # is off, so none runs.
                "ci_config_path": ".gitlab/seed-ci.yml"
                if pipeline
                else ".gitlab/none.yml",
                "auto_devops_enabled": False,
            },
        )
        pid = project["id"]
        ids[path] = (meta["id"], pid)
        if meta["status"] == "empty":
            continue

        def create(rel, content):
            return {
                "action": "create",
                "file_path": rel,
                "encoding": "base64",
                "content": base64.b64encode(content).decode(),
            }

        actions = [
            create(f.relative_to(src).as_posix(), f.read_bytes())
            for f in sorted(src.rglob("*"))
            if f.is_file()
            and f.name != ".fleet.json"
            and ".fleet" not in f.relative_to(src).parts
        ]
        if not actions:  # a project closed to the token still has a commit to hide
            actions.append(create("README.md", b"# Notebooks\n"))
        if pipeline:
            for job in pipeline["jobs"]:
                for artifact in job["artifacts"]:
                    kept = src / ".fleet/artifacts" / job["name"] / artifact
                    actions.append(
                        create(
                            f".fleet-seed/{job['name']}/{artifact}", kept.read_bytes()
                        )
                    )
            actions.append(
                create(".gitlab/seed-ci.yml", seed_ci(path, pipeline).encode())
            )
        message = "Seed lint fleet example"
        gl(
            f"/projects/{pid}/repository/commits",
            {"branch": "main", "commit_message": message, "actions": actions},
        )
        if pipeline and not pipeline["current"]:
            # The default branch moves on without running CI: the latest result is one commit old.
            gl(
                f"/projects/{pid}/repository/commits",
                {
                    "branch": "main",
                    "commit_message": "Docs only [skip ci]",
                    "actions": [create("CHANGELOG.md", b"# Changes\n")],
                },
            )
        if pipeline:
            running[pid] = pipeline["status"]
        if meta["status"] == "forbidden":
            closed = (
                "repository_access_level",
                "merge_requests_access_level",
                "builds_access_level",
            )
            gl(f"/projects/{pid}", dict.fromkeys(closed, "disabled"), method="PUT")
    return ids, running


def wait(gl, running):
    deadline = time.time() + 900
    while running and time.time() < deadline:
        for pid, want in sorted(running.items()):
            pipes = [
                p
                for p in gl(f"/projects/{pid}/pipelines?per_page=5")
                if p["status"] != "skipped"
            ]
            if pipes and pipes[0]["status"] in ("success", "failed", "canceled"):
                if pipes[0]["status"] != want:
                    raise RuntimeError(
                        f"seed pipeline for project {pid} ended {pipes[0]['status']}, not {want}"
                    )
                del running[pid]
        time.sleep(3)
    if running:
        raise RuntimeError(
            f"seed pipelines still running for projects {sorted(running)}"
        )


def portal_copy(portal, tmp, url, live_top):
    """The portal, reading the live group: its gitlab connector's group and url rewritten."""
    out = Path(tmp) / "portal"
    shutil.copytree(
        portal,
        out,
        ignore=shutil.ignore_patterns(
            "fleet",
            "fixtures",
            "local",
            "eslint-only",
            "any-compatible",
            "defaults",
            "tools",
        ),
    )
    manifest = (out / "seikika.yaml").read_text()
    manifest = re.sub(
        r"(?m)^(      group: ).*$", rf"\g<1>{live_top}", manifest, count=1
    )
    manifest = re.sub(r"(?m)^(      url: ).*$", rf"\g<1>{url}", manifest, count=1)
    manifest = re.sub(
        r"(?m)^(  - package: )(\.\.|\.\./\.\./packages/frontend-lint)$",
        rf"\g<1>{PACKAGE}",
        manifest,
    )
    (out / "seikika.yaml").write_text(manifest)
    return out


def records(lines):
    found = {}
    for line in lines.splitlines():
        message = json.loads(line)
        if message.get("type") == "record":
            found[message["externalId"]] = {
                "kind": message["kind"],
                "data": message["data"],
            }
    return found


def neutral(rows):
    """Pipeline and job ids are GitLab's own counters; neither side's is meaningful."""
    text = re.sub(r"/jobs/\d+/", "/jobs/N/", json.dumps(rows, sort_keys=True))
    rows = json.loads(text)
    for row in rows.values():
        data = row["data"]
        if isinstance(data.get("pipeline"), dict):
            data["pipeline"]["id"] = 0
        elif "pipeline" in data:
            data["pipeline"] = 0
    return rows


def normalize(live, gl, url, top, live_top, ids):
    """The live records as the fake API's fixtures name things."""
    text = json.dumps(live, sort_keys=True).replace(url, FIXTURE_ORIGIN)
    text = text.replace(f'"{live_top}', f'"{top}').replace(f"/{live_top}/", f"/{top}/")
    for path, (fleet_id, pid) in ids.items():
        text = re.sub(
            rf"(gitlab:[a-z-]+/|/projects/){pid}\b", rf"\g<1>{fleet_id}", text
        )
        text = text.replace(f'"id": {pid},', f'"id": {fleet_id},')
        live_path = urllib.parse.quote(live_top + path[len(top) :], safe="")
        try:
            head = gl(f"/projects/{live_path}/repository/branches/main")["commit"]["id"]
        except RuntimeError:
            continue  # empty, or closed to the reading token
        text = text.replace(head, HEAD)
        for p in gl(f"/projects/{pid}/pipelines?per_page=5"):
            if p["sha"] != head:
                text = text.replace(p["sha"], PREVIOUS)
    return json.loads(text)


def check_fleet(name, gl, url, tmp):
    fleet, portal, top = FLEETS[name]
    live_top = f"lintfleet-{name}-{uuid.uuid4().hex[:8]}"
    started = time.time()
    ids, running = seed(gl, fleet, top, live_top)
    wait(gl, running)
    print(
        f"{name}: seeded {len(ids)} projects into {live_top} in {time.time() - started:.0f}s"
    )

    # The reading credential: a group token with read_api, at Reporter level.
    expires = (datetime.now(UTC).date() + timedelta(days=2)).isoformat()
    group = urllib.parse.quote(live_top, safe="")
    token = gl(
        f"/groups/{group}/access_tokens",
        {
            "name": "lint-audit",
            "scopes": ["read_api"],
            "access_level": 20,
            "expires_at": expires,
        },
    )["token"]
    time.sleep(2)
    env = {**os.environ, "GITLAB_TOKEN": token}

    live_portal = portal_copy(portal, Path(tmp) / name, url, live_top)
    out = subprocess.run(
        [
            BIN / "seikika",
            "connector",
            "records",
            "--name",
            "gitlab",
            "--portal",
            live_portal,
        ],
        cwd=ROOT,
        env=env,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    live = neutral(normalize(records(out), gl, url, top, live_top, ids))
    want = neutral(records((portal / "fixtures/gitlab.ndjson").read_text()))
    failures = [
        f"{rid}: missing from GitLab" for rid in sorted(want.keys() - live.keys())
    ]
    failures += [
        f"{rid}: not in the fixtures" for rid in sorted(live.keys() - want.keys())
    ]
    for rid in sorted(want.keys() & live.keys()):
        a, b = want[rid]["data"], live[rid]["data"]
        for key in sorted(a.keys() | b.keys()):
            if a.get(key) != b.get(key):
                failures.append(
                    f"{rid}.{key}: fixture {a.get(key)!r}, GitLab {b.get(key)!r}"
                )
    print(f"{name}: {len(live)} records read, {len(want)} in the fixtures")

    def levels(p, *flags):
        report = subprocess.run(
            [BIN / "seikika", "report", p, "-o", "json", *flags],
            cwd=ROOT,
            env=env,
            check=True,
            capture_output=True,
            text=True,
        )
        scores = json.loads(report.stdout)["scores"]
        return {
            (card, entity.replace(f":{live_top}/", f":{top}/")): row["level"]
            for card, rows in scores.items()
            for entity, row in rows.items()
        }

    replay, got = levels(portal, "--fixtures"), levels(live_portal)
    for key, level in sorted(replay.items()):
        if got.get(key) != level:
            failures.append(f"{key[0]} {key[1]}: replay {level}, GitLab {got.get(key)}")
    print(f"{name}: {len(replay)} scores compared")
    if name == "example" and os.environ.get("EXAMPLE_REPORT_OUT"):
        target = Path(os.environ["EXAMPLE_REPORT_OUT"]).resolve()
        subprocess.run(
            [BIN / "seikika", "report", live_portal, "-o", "web", "--out", target],
            cwd=ROOT,
            env=env,
            check=True,
        )
        print(f"report: {target}/index.html")
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--fleet", choices=sorted(FLEETS), action="append")
    args = parser.parse_args()
    settings = subprocess.check_output(
        [ROOT / "scripts/gitlab/harness.sh", "env"], text=True
    )
    harness = dict(line.split("=", 1) for line in settings.splitlines())
    url = harness["GITLAB_URL"]
    if not url.startswith("http://127.0.0.1:"):
        raise ValueError("expected a loopback GitLab harness")
    gl = GitLab(url, harness["GITLAB_ROOT_TOKEN"])
    failures = []
    with tempfile.TemporaryDirectory() as tmp:
        for name in args.fleet or sorted(FLEETS):
            failures += check_fleet(name, gl, url, tmp)
    if failures:
        print("\n".join(failures))
        raise SystemExit(f"{len(failures)} differences between the fixtures and GitLab")
    print("GitLab gives the committed fixtures' records and levels")


if __name__ == "__main__":
    main()
