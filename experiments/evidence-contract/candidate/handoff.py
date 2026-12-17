"""Exchange untrusted shadow inputs on one same-repository pull request."""

import hashlib
import io
import json
import os
import re
import stat
import subprocess
import sys
import time
import zipfile
from datetime import datetime, timezone
from pathlib import Path

FILES = {"observation.json": ("ci", "rust-self-portal"), "live.json": ("pages", "build")}
LIMIT = 256 * 1024


class Unavailable(Exception):
    """There is no unique live comparison for this checkout."""


def require(ok):
    if not ok:
        raise ValueError("unexpected handoff data")


def positive(value):
    require(type(value) is int and value > 0)
    return value


def decode(raw):
    def unique(items):
        obj = dict(items)
        require(len(obj) == len(items))
        return obj

    def invalid_number(_):
        raise ValueError("non-finite JSON number")

    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique, parse_constant=invalid_number)


def context():
    env = os.environ
    repo = env["GITHUB_REPOSITORY"]
    require(env["GITHUB_EVENT_NAME"] == "pull_request")
    require(re.fullmatch(r"[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+", repo))
    pr = decode(Path(env["GITHUB_EVENT_PATH"]).read_bytes())["pull_request"]
    repo_id = positive(int(env["GITHUB_REPOSITORY_ID"]))
    for branch in ("head", "base"):
        source = pr[branch]["repo"]
        require(source["id"] == repo_id and source["full_name"] == repo)
    revisions = {"head": pr["head"]["sha"], "base": pr["base"]["sha"], "merge": env["GITHUB_SHA"]}
    require(all(re.fullmatch("[0-9a-f]{40}", sha) for sha in revisions.values()))
    return dict(repo=repo, repository_id=repo_id, pr=positive(pr["number"]), **revisions)


def binding(scope, name, run, attempt):
    workflow, job = FILES[name]
    return dict(scope, workflow=workflow, job=job, run=positive(run), attempt=positive(attempt))


def wrap(path):
    env = os.environ
    identity = binding(context(), path.name, int(env["GITHUB_RUN_ID"]), int(env["GITHUB_RUN_ATTEMPT"]))
    require(env["GITHUB_JOB"] == identity["job"])
    raw = path.read_bytes()
    decode(raw)
    # Transport the exact JSON text, including the original packet spelling.
    encoded = json.dumps({"binding": identity, "payload": raw.decode()}).encode()
    require(len(encoded) <= LIMIT)
    path.write_bytes(encoded)


def github(endpoint):
    return subprocess.run(
        ["gh", "api", "--hostname", "github.com", endpoint],
        capture_output=True, check=True, timeout=30,
    ).stdout


def pages(api, scope):
    # The run API indexes PRs by head. The uploaded binding additionally
    # checks the merge commit. CI and Pages may be rerun independently.
    query = f"workflows/pages.yml/runs?event=pull_request&head_sha={scope['head']}&per_page=30"
    for poll in range(19):
        if poll:
            time.sleep(10)
        data = decode(api(query))
        if data["total_count"] != len(data["workflow_runs"]):
            raise Unavailable
        matches = [
            run for run in data["workflow_runs"]
            if any(
                pr["number"] == scope["pr"] and pr["head"]["sha"] == scope["head"]
                and pr["base"]["sha"] == scope["base"]
                for pr in run["pull_requests"]
            )
        ]
        if not matches:
            continue
        if len(matches) != 1:
            raise Unavailable
        run = matches[0]
        require(run["event"] == "pull_request" and run["path"] == ".github/workflows/pages.yml")
        require(run["head_sha"] == scope["head"])
        require(run["repository"]["id"] == run["head_repository"]["id"] == scope["repository_id"])
        # The upload is sufficient for comparison. It cannot certify the
        # unrelated Pages steps that might still be running afterward.
        if run["status"] == "queued":
            continue
        if (run["status"], run["conclusion"]) not in (("completed", "success"), ("in_progress", None)):
            raise Unavailable
        run_id = positive(run["id"])
        attempt = positive(run["run_attempt"])
        name = f"candidate-pages-{run_id}-{attempt}"
        found = decode(api(f"runs/{run_id}/artifacts?name={name}&per_page=2"))
        if found["total_count"] == 0:
            continue
        require(found["total_count"] == len(found["artifacts"]) == 1)
        return found["artifacts"][0], binding(scope, "live.json", run_id, attempt), run["status"]
    raise Unavailable


def read_artifact(api, meta, name, expected):
    run = meta["workflow_run"]
    require(run["id"] == expected["run"] and run["head_sha"] == expected["head"])
    require(run["repository_id"] == run["head_repository_id"] == expected["repository_id"])
    require(meta["name"] == f"candidate-{expected['workflow']}-{expected['run']}-{expected['attempt']}")
    created = datetime.fromisoformat(meta["created_at"])
    age = (datetime.now(timezone.utc) - created).total_seconds()
    require(age >= -60)
    if meta["expired"] or age > 7200:
        raise Unavailable
    require(positive(meta["size_in_bytes"]) <= LIMIT)
    data = api(f"artifacts/{positive(meta['id'])}/zip")
    require(len(data) == meta["size_in_bytes"])
    require(meta["digest"] == "sha256:" + hashlib.sha256(data).hexdigest())
    # Never extract members or use an archive-supplied URL or filesystem path.
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        (entry,) = archive.infolist()
        require(entry.orig_filename == name and entry.file_size <= LIMIT)
        require(stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG))
        require(not entry.flag_bits & 1 and entry.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED))
        message = decode(archive.read(entry))
    require(set(message) == {"binding", "payload"})
    require(json.dumps(message["binding"], sort_keys=True) == json.dumps(expected, sort_keys=True))
    payload = message["payload"].encode()
    decode(payload)
    return payload


def fetch(dest, call=github):
    scope = context()

    def api(path):
        return call(f"repos/{scope['repo']}/actions/{path}")

    env = os.environ
    # A partial CI rerun can consume an earlier successful producer attempt.
    identity = binding(scope, "observation.json", int(env["GITHUB_RUN_ID"]), int(env["CI_ATTEMPT"]))
    require(identity["attempt"] <= int(env["GITHUB_RUN_ATTEMPT"]))
    artifact_id = positive(int(env["CI_ARTIFACT_ID"]))
    ci = decode(api(f"artifacts/{artifact_id}"))
    require(ci["id"] == artifact_id and ci["digest"] == "sha256:" + env["CI_DIGEST"].removeprefix("sha256:"))
    observations = read_artifact(api, ci, "observation.json", identity)
    source, identity, status = pages(api, scope)
    live = read_artifact(api, source, "live.json", identity)
    dest.mkdir(mode=0o700)
    (dest / "observation.json").write_bytes(observations)
    (dest / "live.json").write_bytes(live)
    print(f"Verified artifacts for PR {scope['pr']} from CI run {ci['workflow_run']['id']} "
          f"and Pages run {identity['run']} ({status}).")


if __name__ == "__main__":
    try:
        _, command, path = sys.argv
        {"wrap": wrap, "fetch": fetch}[command](Path(path))
    except Unavailable:
        print("No fresh, unique artifact pair for this PR checkout.", file=sys.stderr)
        sys.exit(2)
    except Exception:
        # Malformed artifacts and command diagnostics can contain sensitive input.
        sys.exit("Observation handoff failed. Check the job outputs and artifact metadata.")
