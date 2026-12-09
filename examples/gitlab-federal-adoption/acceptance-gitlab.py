"""Replay federal-first adoption on the repository's disposable GitLab CE harness."""

import base64
from copy import deepcopy
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.parse import quote
import uuid

from scan import FILES, GitLab

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = Path(os.environ.get("SEIKIKA_BIN_DIR", ROOT / "target/debug")).resolve()
BUNDLE = "federal-delivery"
READINESS = "repository-readiness"
SECURITY = "security-contact"
TEAM_CARD = "payments-runbook"


def put_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def commit(client, project, files=None, *, update=None, delete=()):
    actions = [
        {"action": action, "file_path": name, "content": content}
        for action, edits in [("create", files or {}), ("update", update or {})]
        for name, content in edits.items()
    ]
    actions.extend({"action": "delete", "file_path": name} for name in delete)
    return client.request(
        f"/projects/{project}/repository/commits",
        data={
            "branch": "main",
            "commit_message": "Federal adoption example [skip ci]",
            "actions": actions,
        },
    )["id"]


def seed_harness(client):
    name = "adoption-" + uuid.uuid4().hex[:12]
    group = client.request("/groups", data={"name": name, "path": name})["id"]
    team = client.request(
        "/groups",
        data={
            "name": "services",
            "path": "services",
            "parent_id": group,
        },
    )["id"]
    projects = {}
    for label, namespace, files in [
        (
            "payments",
            team,
            {
                "README.md": "# Payments",
                "CODEOWNERS": "* @root",
                "RUNBOOK.md": "# Recovery",
            },
        ),
        (
            "ledger",
            team,
            {
                "README.md": "# Ledger",
                "CODEOWNERS": "* @root",
                "SECURITY.md": "# Contact",
            },
        ),
        ("docs", group, {"README.md": "# Docs"}),
        ("empty", group, {}),
    ]:
        project = client.request(
            "/projects",
            data={
                "name": label,
                "namespace_id": namespace,
                "visibility": "private",
            },
        )
        projects[label] = project
        if files:
            commit(client, project["id"], files)
    return name, projects


def checkout(project, target, token):
    basic = base64.b64encode(f"oauth2:{token}".encode()).decode()
    subprocess.run(
        ["git", "clone", "--quiet", project["http_url_to_repo"], target],
        env={
            **os.environ,
            "GIT_TERMINAL_PROMPT": "0",
            "GIT_CONFIG_COUNT": "1",
            "GIT_CONFIG_KEY_0": "http.extraHeader",
            "GIT_CONFIG_VALUE_0": f"Authorization: Basic {basic}",
        },
        check=True,
    )


def manifest(version, local, key, subject):
    role = "adopter" if local else "issuer"
    cards = [READINESS] + ([SECURITY] if version == "2.0.0" else [])
    standard = {
        "title": "Federal delivery",
        "version": version,
        "role": role,
        "kinds": ["Repository"],
        "scorecards": cards,
    }
    federation = {"standards": {BUNDLE: standard}}
    if key:
        standard.update({"authority": key} if local else {"adopters": [key]})
        federation.update(
            {
                "reportSources": {
                    key: {
                        "title": "Federal engineering portal"
                        if local
                        else "Payments portal",
                        "path": f"{key}.json",
                        "public": True,
                        "maxStaleness": "1d",
                    }
                },
                "catalogAliases": [
                    {
                        "source": [key],
                        "kind": "Repository",
                        "from": subject,
                        "to": subject,
                    }
                ],
            }
        )
    return {
        "apiVersion": "seikika.com/v1alpha1",
        "include": [
            {"package": "standards"},
            "payments.yaml" if local else "federal.yaml",
        ]
        + (["team.yaml"] if local else []),
        "campaigns": []
        if local
        else [
            {
                "name": "handoff-ready",
                "title": "Repositories ready for handoff",
                "owner": "group:platform",
                "includes": [{"scorecard": READINESS, "atLeast": "owned"}]
                + (
                    [{"scorecard": SECURITY, "atLeast": "published"}]
                    if SECURITY in cards
                    else []
                ),
            }
        ],
        "federation": federation,
    }


class StandardsRepository:
    """Publish the example package outside the fleet group and vendor immutable commits."""

    def __init__(self, client, group):
        self.client = client
        self.project = client.request(
            "/projects",
            data={
                "name": group + "-standards",
                "visibility": "private",
            },
        )["id"]
        definition = HERE / "standards"
        self.files = {
            path.relative_to(definition).as_posix(): path.read_text()
            for path in sorted(definition.rglob("*"))
            if path.is_file()
        }
        self.revisions = {"1.0.0": commit(client, self.project, self.files)}

    def expand(self):
        path = "fragments/security-contact.yaml"
        self.files[path] = (HERE / "security-contact.yaml").read_text()
        metadata = "seikika-package.yaml"
        self.files[metadata] = self.files[metadata].replace(
            "version: 1.0.0", "version: 2.0.0"
        )
        self.revisions["2.0.0"] = commit(
            self.client,
            self.project,
            {path: self.files[path]},
            update={metadata: self.files[metadata]},
        )

    def vendor(self, destination, version):
        revision = self.revisions[version]
        if destination.exists():
            shutil.rmtree(destination)
        for row in self.client.pages(
            f"/projects/{self.project}/repository/tree", ref=revision, recursive="true"
        ):
            name = row["path"]
            if row["type"] != "blob" or name not in self.files:
                continue
            payload = self.client.request(
                f"/projects/{self.project}/repository/files/{quote(name, safe='')}",
                {"ref": revision},
            )
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(base64.b64decode(payload["content"]))


class Replay:
    def __init__(self, temporary, out, env, subject, standards):
        self.temporary = temporary
        self.out = out
        self.env = env
        self.subject = subject
        self.standards = standards

    def run(self, directory, *args, **kwargs):
        return subprocess.run(
            [BIN / "seikika", *args], cwd=directory, env=self.env, check=True, **kwargs
        )

    def report(
        self,
        checkpoint,
        local,
        version,
        imported=None,
        *,
        suffix=None,
        bad_manifest=False,
    ):
        directory = self.temporary / ("payments" if local else "federal")
        directory.mkdir(exist_ok=True)
        shutil.copyfile(HERE / "scan.py", directory / "scan.py")
        config = "payments.yaml" if local else "federal.yaml"
        shutil.copyfile(HERE / config, directory / config)
        if local:
            shutil.copyfile(HERE / "team.yaml", directory / "team.yaml")
        self.standards.vendor(directory / "standards", version)
        destination = (
            self.out / checkpoint / (suffix or ("team" if local else "federal"))
        )
        key = ("federal" if local else "payments") if imported else None
        if key:
            put_json(directory / f"{key}.json", imported)
        spec = manifest(version, local, key, self.subject)
        path = directory / "seikika.json"
        put_json(path, spec)
        self.run(directory, "validate", path)
        if bad_manifest:
            spec["federation"]["standards"][BUNDLE]["adopters"] = ["typo"]
            put_json(directory / "invalid.json", spec)
            invalid = subprocess.run(
                [BIN / "seikika", "validate", "invalid.json"],
                cwd=directory,
                env=self.env,
                text=True,
                capture_output=True,
            )
            assert (
                invalid.returncode == 1
                and "unknown report source typo" in invalid.stdout + invalid.stderr
            )
        self.run(directory, "report", path, "-o", "web", "--out", destination)
        shutil.copyfile(path, destination / "manifest.json")
        return json.loads((destination / "report.json").read_text())

    def check_guidance(self, checkpoint, version):
        directory = self.temporary / "payments"
        result = self.run(
            directory,
            "skills",
            "publish",
            READINESS,
            "--portal",
            "seikika.json",
            "--format",
            "skill",
            text=True,
            capture_output=True,
        ).stdout
        assert (
            version in result
            and "getting-started" in result
            and "has-codeowners" in result
        ), result
        (self.out / checkpoint / "SKILL.md").write_text(result)


def check_fleet(report, expected):
    assert set(report["catalog"]["Repository"]) == set(expected)
    assert {
        key: score["level"] for key, score in report["scores"][READINESS].items()
    } == expected


def check_parity(federal, team, subject, cards):
    for card in cards:
        assert federal["scores"][card][subject] == team["scores"][card][subject]
    central = federal["entities"][subject]["fields"]
    local = team["entities"][subject]["fields"]
    assert central["revision"] == local["revision"]
    assert central["basis"] == "default branch" and local["basis"] == "working tree"
    assert {name: central.get(name) for name in FILES} == {
        name: local.get(name) for name in FILES
    }


def replay(work, out, client, group, projects, token):
    name, target = "payments", work / "payments"
    subject = f"repository:{projects[name]['id']}"
    checkout(projects[name], target, token)
    env = {
        **os.environ,
        "SEIKIKA_CONNECTORS_DIR": str(BIN),
        "SEIKIKA_STATE_DIR": str(work / "state"),
        "GITLAB_GROUP": group,
        "GITLAB_TOKEN": token,
        "GITLAB_PROJECT_ID": str(projects[name]["id"]),
        "GITLAB_PROJECT_PATH": projects[name]["path_with_namespace"],
    }
    standards = StandardsRepository(client, group)
    run = Replay(work, out, env, subject, standards)
    v1, v2 = "1.0.0", "2.0.0"
    expected = {
        f"repository:{project['id']}": level
        for project, level in zip(
            projects.values(), ["owned", "owned", "documented", "none"], strict=True
        )
    }
    baseline = run.report("01-baseline", False, v1, bad_manifest=True)
    check_fleet(baseline, expected)
    assert baseline["campaigns"]["handoff-ready"]["meeting"] == 2
    empty = f"repository:{projects['empty']['id']}"
    assert set(baseline["scores"][READINESS][empty]["rules"].values()) == {"unknown"}

    # Keep the benchmark publication independent of upward team reports.
    adopted = run.report("02-adoption", True, v1, baseline)
    upload = run.report("02-adoption", True, v1, suffix="team-publication")
    combined = run.report("02-adoption", False, v1, upload)
    check_fleet(combined, expected)
    check_parity(baseline, adopted, subject, [READINESS])
    assert (
        baseline["sharedStandards"][BUNDLE]["fingerprint"]
        == upload["sharedStandards"][BUNDLE]["fingerprint"]
    )
    assert (
        upload["children"] == []
        and upload["scores"][TEAM_CARD][subject]["level"] == "ready"
    )
    # The skill uses the view manifest, including its local package pin.
    run.check_guidance("02-adoption", v1)

    standards.expand()
    federal_v2 = run.report("03-rollout", False, v2, suffix="federal-publication")
    stale = run.report("03-rollout", True, v1, federal_v2)
    combined_v2 = run.report("03-rollout", False, v2, upload)
    check_fleet(combined_v2, expected)
    assert (
        SECURITY not in stale["scores"]
        and federal_v2["campaigns"]["handoff-ready"]["meeting"] == 1
    )
    assert (
        federal_v2["sharedStandards"][BUNDLE]["fingerprint"]
        != upload["sharedStandards"][BUNDLE]["fingerprint"]
    )

    upgraded = run.report("04-catch-up", True, v2, federal_v2)
    upload_v2 = run.report("04-catch-up", True, v2, suffix="team-publication")
    updated = run.report("04-catch-up", False, v2, upload_v2)
    check_fleet(updated, expected)
    check_parity(federal_v2, upgraded, subject, [READINESS, SECURITY])
    run.check_guidance("04-catch-up", v2)

    old_publication = deepcopy(federal_v2)
    old_publication["publication"]["asOf"] = "2000-01-01T00:00:00Z"
    aged = run.report("04-catch-up", True, v2, old_publication, suffix="aged-source")
    assert aged["children"][0]["source"]["status"] == "stale"
    altered = deepcopy(federal_v2)
    altered["sharedStandards"][BUNDLE]["fingerprint"] = baseline["sharedStandards"][
        BUNDLE
    ]["fingerprint"]
    run.report("04-catch-up", True, v2, altered, suffix="definition-drift")

    # The worktree scanner sees an edit before GitLab. The child cannot change
    # the federal verdict or its fleet denominator.
    (target / "CODEOWNERS").unlink()
    (target / "RUNBOOK.md").unlink()
    proposed = run.report("05-regression", True, v2, suffix="team-publication")
    assert proposed["scores"][READINESS][subject]["level"] == "documented"
    assert proposed["scores"][TEAM_CARD][subject]["rules"]["has-runbook"] == "fail"
    isolated = run.report(
        "05-regression", False, v2, proposed, suffix="federal-before-push"
    )
    check_fleet(isolated, expected)
    assert isolated["campaigns"]["handoff-ready"]["meeting"] == 1
    commit(client, projects[name]["id"], delete=["CODEOWNERS"])
    final_federal = run.report("05-regression", False, v2, suffix="federal-publication")
    final_team = run.report("05-regression", True, v2, final_federal)
    expected[subject] = "documented"
    check_fleet(final_federal, expected)
    assert (
        final_team["scores"][READINESS][subject]["rules"]
        == final_federal["scores"][READINESS][subject]["rules"]
    )
    final = run.report("05-regression", False, v2, proposed)
    check_fleet(final, expected)
    put_json(
        out / "subjects.json",
        {"repository": subject, "title": projects[name]["path_with_namespace"]},
    )


def main():
    settings = subprocess.check_output(
        [ROOT / "scripts/gitlab/harness.sh", "env"], text=True
    )
    settings = Path(settings.strip()).read_text()
    harness = dict(row.split("=", 1) for row in settings.splitlines())
    url, token = harness["GITLAB_URL"], harness["GITLAB_ROOT_TOKEN"]
    if not url.startswith("http://127.0.0.1:"):
        raise ValueError("expected the disposable loopback GitLab harness")
    os.environ["GITLAB_URL"] = url
    client = GitLab(url, token)
    group, projects = seed_harness(client)
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        out = Path(os.environ.get("EXAMPLE_REPORT_OUT", work / "reports")).resolve()
        out.mkdir(parents=True, exist_ok=True)
        replay(work, out, client, group, projects, token)
        subprocess.run(
            ["node", ROOT / "npm/report-ui/scripts/gitlab-federal-adoption.mjs", out],
            check=True,
        )
        print(
            "Federal-first adoption, drift, catch-up and regression verified in GitLab and Chromium."
        )


if __name__ == "__main__":
    main()
