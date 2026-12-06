"""Create isolated GitLab CE projects, exercise their gate and verify the job artifacts."""

import base64
import hashlib
import io
import json
from pathlib import Path
import tarfile
import time
from urllib.parse import quote, urlparse
import zipfile

import requests

from lab import wait_ready


class GitLab:
    def __init__(self, path):
        settings = dict(
            line.split("=", 1) for line in path.read_text().splitlines() if "=" in line
        )
        self.url = settings["GITLAB_URL"]
        if urlparse(self.url).hostname not in {"127.0.0.1", "localhost"}:
            raise ValueError(
                "this integration creates projects on a disposable loopback GitLab"
            )
        self.http = requests.Session()
        self.http.headers["PRIVATE-TOKEN"] = settings["GITLAB_ROOT_TOKEN"]

    def request(self, method, path, **kwargs):
        response = self.http.request(
            method, self.url + "/api/v4" + path, timeout=60, **kwargs
        )
        response.raise_for_status()
        return response

    def create(self, path, data):
        return self.request("POST", path, json=data).json()

    def group(self, name, parent=None):
        data = {"name": name, "path": name, "visibility": "private"}
        if parent:
            data["parent_id"] = parent
        return self.create("/groups", data)["id"]

    def policy(self, group, policy):
        project = self.create(
            "/projects",
            {"name": "standards", "namespace_id": group, "visibility": "private"},
        )
        self.policy_api = f"/projects/{project['id']}"
        self.create(
            self.policy_api + "/job_token_scope/groups_allowlist",
            {"target_group_id": group},
        )
        package = policy.parents[2] / "packages/infrastructure"
        floor = {
            "format": "seikika-report/v1",
            "portal": "infrastructure-lab",
            "results": {"infrastructure": {}, "infrastructure-recovery": {}},
            "evidence": {},
        }
        files = {
            ".seikika/seikika.yaml": (package / "examples/portal.yaml").read_bytes(),
            ".seikika/floor.json": json.dumps(floor).encode(),
        }
        for f in [
            package / "collect.py",
            package / "seikika-package.yaml",
            package / "fragments/infrastructure.yaml",
        ]:
            files[".seikika/package/" + f.relative_to(package).as_posix()] = (
                f.read_bytes()
            )
        bundle = io.BytesIO()
        with tarfile.open(fileobj=bundle, mode="w") as archive:
            for name, content in files.items():
                member = tarfile.TarInfo(name)
                member.size = len(content)
                archive.addfile(member, io.BytesIO(content))
        payload = bundle.getvalue()
        digest = hashlib.sha256(payload).hexdigest()
        self.request(
            "PUT",
            self.policy_api + f"/packages/generic/gate/{digest}/policy.tar",
            data=payload,
        )
        ci = (
            (policy / "gitlab-ci.yml")
            .read_text()
            .replace("POLICY_DIGEST", digest)
            .replace("POLICY_PROJECT", str(project["id"]))
        )
        commit = self.create(
            self.policy_api + "/repository/commits",
            {
                "branch": "main",
                "commit_message": "Install gate",
                "actions": [
                    {"action": "create", "file_path": "gate.yml", "content": ci}
                ],
            },
        )
        self.ci_path = f"gate.yml@{project['path_with_namespace']}:{commit['id']}"

    def project(self, stack, group, source):
        name = stack["id"]
        p = self.create(
            "/projects",
            {
                "name": name,
                "namespace_id": group,
                "visibility": "private",
                "initialize_with_readme": True,
                "default_branch": "main",
                "only_allow_merge_if_pipeline_succeeds": True,
                "ci_config_path": self.ci_path,
            },
        )
        api = f"/projects/{p['id']}"
        # A candidate-owned green job deliberately challenges the external required gate.
        files = {".gitlab-ci.yml": b"candidate-job:\n  script: echo candidate passed\n"}
        native = [Path(file) for file in stack["files"]]
        for f in native:
            files["infra/" + f.as_posix()] = (source / f).read_bytes()

        def initialized():
            branches = self.request("GET", api + "/repository/branches").json()
            return any(b["name"] == "main" for b in branches)

        wait_ready(initialized, "GitLab initial commit")
        self.create(api + "/repository/branches", {"branch": "release", "ref": "main"})
        if name not in {"studio-logs", "global-overlay"}:
            self.create(
                api + "/protected_branches",
                {"name": "release", "push_access_level": 0, "merge_access_level": 40},
            )
        under_review = self.create(
            api + "/repository/commits",
            {
                "branch": "candidate",
                "start_branch": "release",
                "commit_message": "Propose infrastructure for " + name,
                "actions": [
                    {
                        "action": "create",
                        "file_path": key,
                        "encoding": "base64",
                        "content": base64.b64encode(value).decode(),
                    }
                    for key, value in files.items()
                ],
            },
        )
        sha = under_review["id"]
        mr = self.create(
            api + "/merge_requests",
            {
                "source_branch": "candidate",
                "target_branch": "release",
                "title": "Review " + name,
            },
        )
        branch = self.request("GET", api + "/repository/branches/release").json()
        guarded = branch["protected"]
        if guarded:
            rules = self.request("GET", api + "/protected_branches/release").json()
            guarded = all(r["access_level"] == 0 for r in rules["push_access_levels"])
        return api, sha, mr, guarded, native

    def checkout(self, api, revision, files, destination):
        for f in files:
            data = self.request(
                "GET",
                api
                + "/repository/files/"
                + quote("infra/" + f.as_posix(), safe="")
                + "/raw",
                params={"ref": revision},
            ).content
            (destination / f).parent.mkdir(parents=True, exist_ok=True)
            (destination / f).write_bytes(data)

    def submit(self, api, inventory, receipt):
        sha = inventory["revision"]
        for file, rows in [("inventory", [inventory]), ("receipts", [receipt])]:
            self.request(
                "PUT",
                f"{self.policy_api}/packages/generic/observations-{api.split('/')[-1]}/{sha}/{file}.json",
                data=json.dumps(rows).encode(),
                headers={"Content-Type": "application/octet-stream"},
            )
        pipeline = self.create(api + "/pipeline", {"ref": "candidate"})
        assert pipeline["sha"] == sha
        return pipeline["id"]

    def verdict(self, api, pipeline, expected, dest, mr):
        until = time.monotonic() + 300
        while time.monotonic() < until:
            status = self.request("GET", f"{api}/pipelines/{pipeline}").json()["status"]
            if status in {"success", "failed", "canceled", "skipped"}:
                break
            time.sleep(1)
        jobs = self.request("GET", f"{api}/pipelines/{pipeline}/jobs").json()
        job = jobs[0]
        if status != expected:
            raise AssertionError(
                f"{api} pipeline {pipeline}: expected {expected}, got {status}; inspect job {job['id']}"
            )
        archive = self.request("GET", f"{api}/jobs/{job['id']}/artifacts").content
        with zipfile.ZipFile(io.BytesIO(archive)) as z:
            verdict = json.loads(z.read("verdict.json"))
            report = json.loads(z.read("public/report.json"))
        assert verdict["exitCode"] == (0 if expected == "success" else 1), verdict
        # GitLab reports the actual merge check for the candidate SHA.
        wanted = {"mergeable"} if expected == "success" else {"ci_must_pass"}

        def decision():
            row = self.request("GET", f"{api}/merge_requests/{mr}").json()
            return (
                row
                if row["detailed_merge_status"] in wanted
                or (expected == "success" and row["state"] == "merged")
                else None
            )

        wait_ready(decision, "GitLab merge check")
        decision_row = decision()
        merge = decision_row["detailed_merge_status"]
        if decision_row["state"] == "merged":
            merge_http = None
            merge = "merged"
        else:
            attempt = self.http.put(
                f"{self.url}/api/v4{api}/merge_requests/{mr}/merge",
                json={"sha": decision_row["sha"]},
                timeout=60,
            )
            merge_http = attempt.status_code
            if expected == "success":
                attempt.raise_for_status()
                assert attempt.json()["state"] == "merged"
            else:
                assert merge_http in (405, 422), (api, merge_http)
                assert (
                    self.request("GET", f"{api}/merge_requests/{mr}").json()["state"]
                    == "opened"
                )
        (dest / "verdict.json").write_text(json.dumps(verdict, indent=2) + "\n")
        return dict(
            pipeline=pipeline,
            job=job["id"],
            status=status,
            merge=merge,
            mergeHTTP=merge_http,
            jobUrl=job["web_url"],
            finishedAt=job["finished_at"],
        ), report
