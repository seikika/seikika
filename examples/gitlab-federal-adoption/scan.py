"""Emit the same repository evidence from GitLab's REST API or from a checkout."""

from datetime import datetime, timezone
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

FILES = {
    "readme": "README.md",
    "owners": "CODEOWNERS",
    "security": "SECURITY.md",
}
LOCAL_FILES = {**FILES, "runbook": "RUNBOOK.md"}


class NoRedirect(HTTPRedirectHandler):
    """Keep the GitLab token on the specified origin."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class GitLab:
    def __init__(self, url, token):
        parsed = urlsplit(url)
        loopback = parsed.hostname in {"localhost", "127.0.0.1", "::1"}
        if (
            (parsed.scheme != "https" and not (parsed.scheme == "http" and loopback))
            or not parsed.hostname
            or parsed.username is not None
            or parsed.query
            or parsed.fragment
        ):
            raise ValueError(
                "set GITLAB_URL to an HTTPS GitLab base URL or loopback HTTP"
            )
        self.api = url.rstrip("/") + "/api/v4"
        self.headers = {"PRIVATE-TOKEN": token, "Content-Type": "application/json"}
        self.opener = build_opener(NoRedirect())

    def request(self, path, params=None, data=None):
        url = self.api + path + ("?" + urlencode(params) if params else "")
        request = Request(
            url,
            headers=self.headers,
            data=json.dumps(data).encode() if data is not None else None,
        )
        with self.opener.open(request, timeout=30) as response:
            return json.load(response)

    def pages(self, path, **params):
        # Request one more page when the current page is full. GitLab can omit
        # total and next-page headers. Bound the scan and fail on a truncated list.
        for page in range(1, 1001):
            batch = self.request(path, {**params, "per_page": 100, "page": page})
            yield from batch
            if len(batch) < 100:
                return
        raise RuntimeError(f"GitLab pagination limit reached for {path}")


def evidence(project, title, revision, basis, paths=(), diagnostic=None):
    files = LOCAL_FILES if basis == "working tree" else FILES
    return {
        "type": "record",
        "observed_at": datetime.now(timezone.utc)
        .isoformat(timespec="seconds")
        .replace("+00:00", "Z"),
        "kind": "repository",
        "externalId": f"repository:{project}",
        "data": {
            "project": project,
            "title": title,
            "revision": revision,
            "basis": basis,
            "diagnostic": diagnostic,
            **{
                field: path in paths if diagnostic is None else None
                for field, path in files.items()
            },
        },
    }


def federal_scan(client, group):
    projects = client.pages(
        f"/groups/{quote(group, safe='')}/projects",
        include_subgroups="true",
        with_shared="false",
        archived="false",
        order_by="id",
    )
    for project in projects:
        pid, title = project["id"], project["path_with_namespace"]
        branch = project.get("default_branch")
        revision, paths, diagnostic = None, set(), None
        if not branch:
            diagnostic = "The project has no default branch to scan."
        else:
            try:
                revision = client.request(
                    f"/projects/{pid}/repository/branches/{quote(branch, safe='')}"
                )["commit"]["id"]
                paths = {
                    row["path"]
                    for row in client.pages(
                        f"/projects/{pid}/repository/tree", ref=revision
                    )
                    if row["type"] == "blob" and row["mode"] in {"100644", "100755"}
                }
            except (OSError, ValueError, KeyError, RuntimeError) as error:
                diagnostic = (
                    f"The GitLab tree could not be verified ({type(error).__name__})."
                )
        yield evidence(pid, title, revision, "default branch", paths, diagnostic)


def local_scan(root, project, title):
    revision = subprocess.check_output(
        ["git", "-C", root, "rev-parse", "HEAD"], text=True
    ).strip()
    paths = set()
    for name in LOCAL_FILES.values():
        try:
            if stat.S_ISREG((Path(root) / name).lstat().st_mode):
                paths.add(name)
        except FileNotFoundError:
            continue
    return evidence(project, title, revision, "working tree", paths)


def main():
    if sys.argv[1:] == ["federal"]:
        client = GitLab(os.environ["GITLAB_URL"], os.environ["GITLAB_TOKEN"])
        for record in federal_scan(client, os.environ["GITLAB_GROUP"]):
            print(json.dumps(record))
    elif sys.argv[1:] == ["local"]:
        print(
            json.dumps(
                local_scan(
                    ".",
                    int(os.environ["GITLAB_PROJECT_ID"]),
                    os.environ["GITLAB_PROJECT_PATH"],
                )
            )
        )
    else:
        raise SystemExit("usage: scan.py federal|local")


if __name__ == "__main__":
    main()
