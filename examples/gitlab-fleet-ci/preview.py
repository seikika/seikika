"""Score a working copy of .gitlab-ci.yml with the fleet standard and GitLab CI Lint."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import urllib.request

EXAMPLE = Path(__file__).resolve().parent


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def preview(project, config, output):
    url = os.environ["GITLAB_URL"].rstrip("/")
    request = urllib.request.Request(
        f"{url}/api/v4/projects/{project}/ci/lint",
        data=json.dumps({"content": config.read_text()}).encode(),
        headers={
            "Content-Type": "application/json",
            "PRIVATE-TOKEN": os.environ["GITLAB_TOKEN"],
        },
    )
    with urllib.request.build_opener(NoRedirect()).open(
        request, timeout=30
    ) as response:
        result = json.load(response)
    if type(result.get("valid")) is not bool:
        raise ValueError("GitLab returned no CI Lint verdict")
    record = {
        "type": "record",
        "kind": "project",
        "externalId": f"gitlab:project/{project}",
        "data": {
            "id": project,
            "path": f"Working copy of project {project}",
            "ciLint": {
                "valid": result["valid"],
                "revision": None,
                "diagnostics": result["errors"] + result["warnings"],
            },
        },
    }
    with tempfile.TemporaryDirectory() as temp:
        portal = Path(temp)
        for name in ("seikika.yaml", "standard.yaml", "standard.test.yaml"):
            shutil.copy(EXAMPLE / name, portal / name)
        (portal / "fixtures").mkdir()
        (portal / "fixtures/gitlab.ndjson").write_text(json.dumps(record) + "\n")
        subprocess.run(
            [
                "seikika",
                "report",
                str(portal),
                "--fixtures",
                "-o",
                "web",
                "--out",
                output,
            ],
            check=True,
        )
    report = json.loads((Path(output) / "report.json").read_text())
    return report["campaigns"]["validate-ci"]["entities"][f"project:{project}"][
        "meeting"
    ]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=int, help="numeric GitLab project ID")
    parser.add_argument("config", type=Path)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    raise SystemExit(0 if preview(args.project, args.config, args.out) else 1)
