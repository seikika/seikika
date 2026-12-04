"""The fleet report against a real GitLab: seed the example's projects into a disposable GitLab CE
group, let their pipelines publish lint reports, mirror the group with tools/mirror.py using a
read-only group token, and check that lint-inventory sees what it sees in the committed replay.

The pipelines replay the committed reports (`.fleet-seed/`, rewritten to the runner's project
directory) instead of installing Node and ESLint on the runner: this checks GitLab's side
(listing, sparse clone, artifacts, revisions, access), not the linters, which regen-evidence.mjs
runs. The central scan and the Jenkins project's evidence are replay-only.
"""

import base64
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import uuid
from datetime import UTC, datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = Path(os.environ.get("SEIKIKA_BIN_DIR", ROOT / "target/debug")).resolve()
FLEET = HERE / "fleet"
INVENTORY = ROOT / "npm/lint-inventory/bin/lint-inventory.mjs"

# Fields that must agree between the replay and the live mirror, per lint unit.
STATIC = [
    "frontend",
    "engine",
    "configFormat",
    "configured",
    "configImports",
    "rulesOn",
    "rulesOff",
    "ciLints",
    "ciBlocking",
    "hook",
    "hookLints",
    "agentDocsNameLint",
    "bulkSuppressed",
]
MEASURED = [
    "measuredFiles",
    "errors",
    "warnings",
    "inlineSuppressed",
    "topRules",
    "measuredCurrent",
]


def main():
    settings = subprocess.check_output(
        [ROOT / "scripts/gitlab/harness.sh", "env"], text=True
    )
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
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            raise RuntimeError(
                f"GitLab {path}: HTTP {error.code}: {error.read(512).decode()}"
            ) from error

    metas = sorted(
        (json.loads(p.read_text()) for p in FLEET.rglob(".fleet.json")),
        key=lambda m: m["id"],
    )
    root_name = "lintfleet-" + uuid.uuid4().hex[:10]
    root_group = gl("/groups", {"name": root_name, "path": root_name})["id"]
    groups = {"acme": root_group}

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

    def live_path(p):
        return root_name + p[len("acme") :]

    ids = {}
    for meta in metas:
        src = FLEET / meta["path"]
        options = {
            "name": meta["path"].rsplit("/", 1)[1],
            "namespace_id": group_for(meta["path"]),
            "visibility": "private",
        }
        if meta["artifacts"]:
            options["ci_config_path"] = ".gitlab/seed-ci.yml"
        pid = gl("/projects", options)["id"]
        ids[meta["path"]] = pid
        if meta["status"] == "empty":
            continue
        actions = []
        if (
            meta["status"] == "error"
        ):  # the fixture has no files; give it a commit to hide
            actions.append(
                {
                    "action": "create",
                    "file_path": "README.md",
                    "content": "# ML notebooks\n",
                }
            )
        for f in sorted(p for p in src.rglob("*") if p.is_file()):
            rel = f.relative_to(src).as_posix()
            if rel == ".fleet.json" or rel.startswith(".fleet/"):
                continue
            actions.append(
                {
                    "action": "create",
                    "file_path": rel,
                    "encoding": "base64",
                    "content": base64.b64encode(f.read_bytes()).decode(),
                }
            )
        jobs = []
        for a in meta["artifacts"]:
            seed = f".fleet-seed/{a['job']}/{Path(a['file']).name}"
            actions.append(
                {
                    "action": "create",
                    "file_path": seed,
                    "encoding": "base64",
                    "content": base64.b64encode(
                        (src / a["file"]).read_bytes()
                    ).decode(),
                }
            )
            out = Path(a["file"]).name
            jobs.append(
                f"{a['job']}:\n  script:\n"
                f'    - sed "s#/builds/{meta["path"]}/#$CI_PROJECT_DIR/#g" {seed} > {out}\n'
                f"  artifacts:\n    paths: [{out}]\n"
            )
        if jobs:
            actions.append(
                {
                    "action": "create",
                    "file_path": ".gitlab/seed-ci.yml",
                    "content": "\n".join(jobs),
                }
            )
        stale = any(a["revision"] != meta["revision"] for a in meta["artifacts"])
        gl(
            f"/projects/{pid}/repository/commits",
            {
                "branch": "main",
                "commit_message": "Seed lint fleet example",
                "actions": actions,
            },
        )
        if stale:  # the default branch moves on without a pipeline, so the artifact is one commit old
            gl(
                f"/projects/{pid}/repository/commits",
                {
                    "branch": "main",
                    "commit_message": "Docs only [skip ci]",
                    "actions": [
                        {
                            "action": "create",
                            "file_path": "CHANGELOG.md",
                            "content": "# Changes\n",
                        }
                    ],
                },
            )
        if meta["status"] == "error":
            # Listed, with a default branch, but its code is closed to the audit token.
            closed = {
                k: "disabled"
                for k in (
                    "repository_access_level",
                    "merge_requests_access_level",
                    "builds_access_level",
                )
            }
            gl(f"/projects/{pid}", closed, method="PUT")

    # Wait for every seeded pipeline to finish.
    deadline = time.time() + 600
    pending = {p for m, p in ((m, ids[m["path"]]) for m in metas) if m["artifacts"]}
    while pending and time.time() < deadline:
        for pid in sorted(pending):
            # The stale project's later `[skip ci]` commit adds a newer, skipped pipeline.
            pipes = [
                p
                for p in gl(f"/projects/{pid}/pipelines?per_page=5")
                if p["status"] != "skipped"
            ]
            if pipes and pipes[0]["status"] in ("success", "failed", "canceled"):
                if pipes[0]["status"] != "success":
                    raise RuntimeError(
                        f"seed pipeline for project {pid} ended {pipes[0]['status']}"
                    )
                pending.discard(pid)
        time.sleep(3)
    if pending:
        raise RuntimeError(
            f"seed pipelines still running for projects {sorted(pending)}"
        )

    # The audit credential: a group token with read_api and read_repository, Developer level.
    expires = (datetime.now(UTC).date() + timedelta(days=2)).isoformat()
    token = gl(
        f"/groups/{root_group}/access_tokens",
        {
            "name": "lint-audit",
            "scopes": ["read_api", "read_repository"],
            "access_level": 30,
            "expires_at": expires,
        },
    )["token"]
    time.sleep(2)

    with tempfile.TemporaryDirectory() as tmp:
        mirror = Path(tmp) / "fleet"
        env = {**os.environ, "GITLAB_TOKEN": token}
        started = time.time()
        subprocess.run(
            [
                sys.executable,
                HERE / "tools/mirror.py",
                "--url",
                url,
                "--group",
                root_name,
                "--out",
                mirror,
            ],
            env=env,
            check=True,
        )
        elapsed = time.time() - started

        def scan(directory):
            out = subprocess.check_output(
                ["node", INVENTORY, "scan", directory, "--fleet", "--format", "json"],
                text=True,
            )
            return {r["externalId"]: r for r in json.loads(out)}

        replay, live = scan(FLEET), scan(mirror)
        failures = []
        for meta in metas:
            lp = live_path(meta["path"])
            project_live = live.get(f"project:{ids[meta['path']]}")
            if project_live is None or project_live["status"] != meta["status"]:
                failures.append(
                    f"{meta['path']}: status {project_live and project_live['status']} != {meta['status']}"
                )
                continue
            for rid, row in replay.items():
                if row["kind"] != "lint-unit" or row["project"] != meta["path"]:
                    continue
                twin = live.get(f"unit:{lp}:{row['path']}")
                if twin is None:
                    failures.append(f"{rid}: missing from the live mirror")
                    continue
                fields = STATIC + (MEASURED if row["measuredBy"] == "ci" else [])
                for f in fields:
                    if row[f] != twin[f]:
                        failures.append(
                            f"{rid}.{f}: replay {row[f]!r}, live {twin[f]!r}"
                        )
        units = sum(1 for r in live.values() if r["kind"] == "lint-unit")
        print(
            f"mirror: {len(metas)} seeded projects, {units} lint units, {elapsed:.1f}s"
        )

        report = Path(
            os.environ.get("EXAMPLE_REPORT_OUT", Path(tmp) / "report")
        ).resolve()
        portal = Path(tmp) / "portal"
        shutil.copytree(
            HERE, portal, ignore=shutil.ignore_patterns("fleet", "fixtures")
        )
        manifest = (
            (portal / "seikika.yaml")
            .read_text()
            .replace("examples/frontend-lint-fleet/fleet", str(mirror))
        )
        manifest = manifest.replace(
            "../../packages/frontend-lint", str(ROOT / "packages/frontend-lint")
        )
        manifest = manifest.replace("unit:acme/", f"unit:{root_name}/")
        (portal / "seikika.yaml").write_text(manifest)
        subprocess.run(
            [BIN / "seikika", "report", portal, "-o", "web", "--out", report],
            cwd=ROOT,
            check=True,
        )
        print(f"report: {report}/index.html")

        # Levels: the same everywhere except where the replay has central-scan evidence, which
        # the live run does not produce.
        def levels(p, *flags):
            out = subprocess.check_output(
                [BIN / "seikika", "report", p, "-o", "json", *flags],
                cwd=ROOT,
                text=True,
            )
            return {
                k: v["level"]
                for k, v in json.loads(out)["scores"]["frontend-lint"].items()
            }

        central = {
            f"unit:{m['path']}:"
            for m in metas
            if m.get("central") or m.get("centralError")
        }
        want = {
            k.replace("unit:acme/", f"unit:{root_name}/"): v
            for k, v in levels(HERE, "--fixtures").items()
            if not any(k.startswith(c) for c in central)
        }
        got = levels(portal)
        for k, v in sorted(want.items()):
            if got.get(k) != v:
                failures.append(f"{k}: level replay {v}, live {got.get(k)}")
        print(f"levels: {len(want)} units compared")

    if failures:
        print("\n".join(failures))
        raise SystemExit(
            f"{len(failures)} differences between the replay and the live mirror"
        )
    print("live mirror matches the replay for every lint unit")


if __name__ == "__main__":
    main()
