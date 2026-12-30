#!/usr/bin/env python3
"""Measure what the maintainer loop cost since the last retrospective, from GitHub Actions.

    python3 scripts/retro.py [--days N] [--json FILE]      (mise run retro:evidence)

It lists the steps that failed most, the runs that were started again or cancelled, and how many
failures came from the machinery rather than the change: an exhausted API quota, a full disk, a
download that was refused, a timeout. Such a failure tells the author nothing and costs a rerun.
Then it lists the open friction reports, oldest first.

These numbers show where to look. What sessions worked around without a word is not in them:
docs/design/maintainer-retrospectives.md says how to find that.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
import json
import re
import subprocess
import sys
import time

REPO = "repos/seikika/seikika"
# What a log says when the machinery failed. The first match names the cause.
CAUSES = {
    "GitHub API quota": r"API rate limit exceeded|secondary rate limit",
    "disk full": r"No space left on device",
    "download refused": r"curl: \(22\)|curl: \(28\)|Could not resolve host|TLS handshake timeout",
    "timed out": r"exceeded the maximum execution time|The operation was canceled",
    "HTTP 5xx": r"HTTP 50[0-9]|502 Bad Gateway|503 Service Unavailable",
}
FAILED = {"failure", "timed_out", "startup_failure"}


def api(path):
    # One round makes hundreds of calls, and GitHub answers a few with a 502.
    for wait in (2, 8, 0):
        done = subprocess.run(["gh", "api", path], capture_output=True, text=True)
        if not done.returncode or not re.search(r"HTTP 5\d\d", done.stderr):
            break
        time.sleep(wait)
    if done.returncode:
        raise RuntimeError(f"gh api {path.split('?')[0]}: {done.stderr.strip()}")
    return done.stdout


def pages(path, key=None):
    """Every item of a paged list. GitHub shows at most 1,000 runs for one search."""
    items = []
    for page in range(1, 11):
        got = json.loads(api(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}"))
        got = got[key] if key else got
        items += got
        if len(got) < 100:
            return items
    print(f"retro: only the newest {len(items)} of {path.split('?')[0]} were read", file=sys.stderr)
    return items


def moment(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def cause_of(log):
    """The machinery failure a job log shows, or None when it points at the change."""
    return next((name for name, sign in CAUSES.items() if re.search(sign, log)), None)


def failed_jobs(run):
    jobs = pages(f"{REPO}/actions/runs/{run['id']}/jobs?filter=all", "jobs")
    found = []
    for job in jobs:
        # merge-readiness only repeats that another job failed.
        if job["conclusion"] not in FAILED or job["name"] == "merge-readiness":
            continue
        steps = [s["name"] for s in job["steps"] if s["conclusion"] in FAILED]
        try:
            cause = cause_of(api(f"{REPO}/actions/jobs/{job['id']}/logs"))
        except RuntimeError:
            cause = "log not readable"
        spent = moment(job["completed_at"]) - moment(job["started_at"])
        found.append({
            "workflow": run["name"], "job": job["name"], "step": steps[0] if steps else "(no step)",
            "cause": cause, "minutes": spent.total_seconds() / 60, "url": job["html_url"],
        })
    return found


def summary(runs, jobs, issues, days):
    ended = [r for r in runs if r["conclusion"] not in (None, "skipped")]
    failed = [r for r in ended if r["conclusion"] in FAILED]
    machinery = [j for j in jobs if j["cause"] and j["cause"] != "log not readable"]
    steps = Counter((j["workflow"], j["job"], j["step"]) for j in jobs)
    example = {(j["workflow"], j["job"], j["step"]): j for j in jobs}
    return {
        "days": days,
        "runs": len(ended),
        "failed": len(failed),
        "cancelled": sum(r["conclusion"] == "cancelled" for r in ended),
        "reruns": sum(r["run_attempt"] - 1 for r in ended),
        "failedJobs": len(jobs),
        "failedByMachinery": len(machinery),
        "unreadLogs": sum(j["cause"] == "log not readable" for j in jobs),
        "failedJobMinutes": round(sum(j["minutes"] for j in jobs)),
        "causes": dict(Counter(j["cause"] for j in machinery).most_common()),
        "steps": [
            {"where": " / ".join(key), "failures": n, "example": example[key]["url"]}
            for key, n in steps.most_common(10)
        ],
        "friction": [
            {"number": i["number"], "title": i["title"], "opened": i["created_at"][:10]}
            for i in sorted(issues, key=lambda i: i["created_at"]) if "pull_request" not in i
        ],
    }


def text(s):
    share = f"{s['failedByMachinery'] * 100 // s['failedJobs']}%" if s["failedJobs"] else "none"
    lines = [
        f"## The maintainer loop, last {s['days']} days", "",
        "| Measure | Count |", "|---|---|",
        f"| Workflow runs that ended | {s['runs']} |",
        f"| Failed | {s['failed']} |",
        f"| Cancelled | {s['cancelled']} |",
        f"| Started again by hand | {s['reruns']} |",
        f"| Failed jobs | {s['failedJobs']} ({s['failedJobMinutes']} runner minutes) |",
        f"| … whose log shows the machinery failing | {s['failedByMachinery']} ({share}) |",
        f"| … whose log could not be read | {s['unreadLogs']} |", "",
    ]
    lines += [f"- {cause}: {n}" for cause, n in s["causes"].items()]
    lines += ["", "### Steps that failed most", ""]
    lines += [f"- {x['failures']}× {x['where']} ([example]({x['example']}))" for x in s["steps"]]
    lines += ["", f"### Open friction reports ({len(s['friction'])}), oldest first", ""]
    lines += [f"- #{i['number']} ({i['opened']}) {i['title']}" for i in s["friction"]]
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--days", type=float, default=1, help="how far back to look (default 1)")
    parser.add_argument("--json", metavar="FILE", help="also write the numbers here")
    args = parser.parse_args(argv)
    since = datetime.now(timezone.utc) - timedelta(days=args.days)
    try:
        runs = pages(f"{REPO}/actions/runs?created=%3E%3D{since:%Y-%m-%dT%H:%M:%SZ}", "workflow_runs")
        # A run that passed on its second attempt failed on its first.
        broken = [r for r in runs if r["conclusion"] in FAILED or r["run_attempt"] > 1]
        with ThreadPoolExecutor(8) as pool:
            jobs = [job for found in pool.map(failed_jobs, broken) for job in found]
        issues = pages(f"{REPO}/issues?labels=friction&state=open")
    except RuntimeError as error:
        print(f"retro: {error}", file=sys.stderr)
        return 2
    result = summary(runs, jobs, issues, f"{args.days:g}")
    print(text(result))
    if args.json:
        with open(args.json, "w", encoding="utf-8") as out:
            json.dump(result, out, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main())
