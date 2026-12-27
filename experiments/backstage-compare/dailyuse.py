#!/usr/bin/env python3
"""The daily-use benchmark's deterministic channel: the API surface that backs both products' web
UIs. For each weekly snapshot it starts an arm on a fresh database, loads that week's catalog, then
answers every role task through the product's own read API and grades the answer against ground
truth (dailyuse_truth.py). Per task it records correctness, wall latency and effort (HTTP calls).

This is the "person using the browser" channel: the UI renders exactly these catalog reads. The
agent-via-MCP channel is dailyuse_agent.py.

Usage: dailyuse.py <arm: seikika|backstage> <week-dir> <out.json>

The arms reuse measure.py's start/ready/load plumbing; only the read primitives and grading are
here. Both arms authenticate with the full-access bench token, so this channel measures whether the
product can *answer* the question, not per-user authorization (the OpenFGA detail check is probed
separately and noted in the write-up)."""
import json
import sys
import time
import urllib.error
import urllib.parse
from pathlib import Path

import measure
from dailyuse_truth import load as load_org
from dailyuse_truth import tasks as build_tasks

HERE = Path(__file__).resolve().parent


class Calls:
    """Counts HTTP calls while answering one task (the task's 'effort')."""

    def __init__(self, get):
        self._get = get
        self.n = 0

    def get(self, url, headers, timeout=10):
        self.n += 1
        return self._get(url, headers, timeout)

    def maybe_get(self, url, headers, timeout=10):
        """Like get, but a 404 (measure.get raises HTTPError on it) returns (404, None) instead of
        raising — for presence checks on entities that may have been retired."""
        self.n += 1
        try:
            return self._get(url, headers, timeout)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return 404, None
            raise


class SeikikaDU(measure.Seikika):
    """Seikika arm over the daily-use portal (users + membership)."""

    def start(self, catalog, fresh=True):
        import os
        import subprocess
        if fresh:
            measure.psql("DROP DATABASE IF EXISTS bench_seikika")
            measure.psql("CREATE DATABASE bench_seikika")
        env = dict(os.environ, SEIKIKA_CONNECTORS="off", RUST_LOG="warn",
                   SEIKIKA_AUTH_MODE="token", SEIKIKA_PATS=f"bench=tbx_{measure.TOKEN}",
                   SEIKIKA_CONNECTOR_TOKENS=f"catalog=conn_{measure.TOKEN}",
                   SEIKIKA_OPENFGA_BIN=os.environ.get("SEIKIKA_OPENFGA_BIN",
                                                      "/tmp/tools/openfga"))
        env["DATABASE_URL"] = measure.PG + "/bench_seikika"
        return subprocess.Popen(
            [measure.SEIKIKA, "serve", str(HERE / "portal-dailyuse"),
             "--listen", f"127.0.0.1:{self.port}"],
            env=env, stdout=self.log, stderr=subprocess.STDOUT)

    # --- read primitives ---
    def get_component(self, c, calls):
        status, body = calls.maybe_get(f"{self.base}/v1/entities/component:{c}", self.headers)
        if status == 404:
            return None
        f = json.loads(body)["fields"]
        return {"owner": f.get("owner"), "system": f.get("system"),
                "lifecycle": f.get("lifecycle")}

    def _list(self, filter_cel, calls):
        q = urllib.parse.quote(filter_cel)
        url = f"{self.base}/v1/entities?kind=Component&limit=100&filter={q}"
        names = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            names += [e["id"].removeprefix("component:") for e in page["items"]]
            cur = page.get("next_cursor")
            url = cur and (f"{self.base}/v1/entities?kind=Component&limit=100&filter={q}"
                           f"&cursor={urllib.parse.quote(cur)}")
        return names

    def owned(self, g, calls):
        return self._list(f"entity.owner=='group:{g}'", calls)

    def in_system(self, s, calls):
        return self._list(f"entity.system=='system:{s}'", calls)

    def all_components(self, calls):
        url = f"{self.base}/v1/entities?kind=Component&limit=100"
        out = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            out += [{"name": e["id"].removeprefix("component:"),
                     "owner": e["fields"].get("owner", "").removeprefix("group:"),
                     "lifecycle": e["fields"].get("lifecycle")} for e in page["items"]]
            cur = page.get("next_cursor")
            url = cur and (f"{self.base}/v1/entities?kind=Component&limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return out

    def all_group_names(self, calls):
        url = f"{self.base}/v1/entities?kind=Group&limit=100"
        out = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            out += [e["id"].removeprefix("group:") for e in page["items"]]
            cur = page.get("next_cursor")
            url = cur and (f"{self.base}/v1/entities?kind=Group&limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return out

    def group_members(self, g, calls):
        status, body = calls.maybe_get(f"{self.base}/v1/entities/group:{g}", self.headers)
        if status == 404:
            return None
        return [m.removeprefix("user:") for m in json.loads(body)["fields"].get("members", [])]

    def user_teams(self, p, calls):
        """The teams a person is on. The reserved User kind does not surface the mapped memberOf
        field, so read it from the group side (membership rides on group.members); one group list
        answers it."""
        url = f"{self.base}/v1/entities?kind=Group&limit=100"
        teams = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            for e in page["items"]:
                if p in [m.removeprefix("user:") for m in e["fields"].get("members", [])]:
                    teams.append(e["id"].removeprefix("group:"))
            cur = page.get("next_cursor")
            url = cur and (f"{self.base}/v1/entities?kind=Group&limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return sorted(teams)


class BackstageDU(measure.Backstage):
    """Backstage arm over the same evolving catalog."""

    def get_component(self, c, calls):
        status, body = calls.maybe_get(
            f"{self.base}/api/catalog/entities/by-name/component/default/{c}", self.headers)
        if status == 404:
            return None
        e = json.loads(body)
        return {"owner": e["spec"].get("owner", ""), "system": e["spec"].get("system"),
                "lifecycle": e["spec"].get("lifecycle")}

    def _byquery(self, filt, calls):
        url = (f"{self.base}/api/catalog/entities/by-query?limit=100&filter={filt}")
        names = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            names += [e["metadata"]["name"] for e in page["items"]]
            cur = page.get("pageInfo", {}).get("nextCursor")
            url = cur and (f"{self.base}/api/catalog/entities/by-query?limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return names

    def owned(self, g, calls):
        return self._byquery(f"kind=component,spec.owner=group:{g}", calls)

    def in_system(self, s, calls):
        return self._byquery(f"kind=component,spec.system={s}", calls)

    def all_components(self, calls):
        url = f"{self.base}/api/catalog/entities/by-query?limit=100&filter=kind=component"
        out = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            for e in page["items"]:
                out.append({"name": e["metadata"]["name"],
                            "owner": e["spec"].get("owner", "").removeprefix("group:"),
                            "lifecycle": e["spec"].get("lifecycle")})
            cur = page.get("pageInfo", {}).get("nextCursor")
            url = cur and (f"{self.base}/api/catalog/entities/by-query?limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return out

    def all_group_names(self, calls):
        return self._byquery_kind("group", calls)

    def _byquery_kind(self, kind, calls):
        url = f"{self.base}/api/catalog/entities/by-query?limit=100&filter=kind={kind}"
        names = []
        while url:
            page = json.loads(calls.get(url, self.headers)[1])
            names += [e["metadata"]["name"] for e in page["items"]]
            cur = page.get("pageInfo", {}).get("nextCursor")
            url = cur and (f"{self.base}/api/catalog/entities/by-query?limit=100"
                           f"&cursor={urllib.parse.quote(cur)}")
        return names

    def group_members(self, g, calls):
        status, body = calls.maybe_get(
            f"{self.base}/api/catalog/entities/by-name/group/default/{g}", self.headers)
        if status == 404:
            return None
        e = json.loads(body)
        return sorted(r["targetRef"].split("/")[-1]
                      for r in e.get("relations", []) if r["type"] == "hasMember")

    def user_teams(self, p, calls):
        """The teams a person is on, from the user entity's memberOf relations (1 call)."""
        status, body = calls.maybe_get(
            f"{self.base}/api/catalog/entities/by-name/user/default/{p}", self.headers)
        if status == 404:
            return []
        e = json.loads(body)
        return sorted(r["targetRef"].split("/")[-1]
                      for r in e.get("relations", []) if r["type"] == "memberOf")


def norm_scalar(s):
    return (s or "").split(":")[-1]


def answer(arm, task, calls):
    """Answer one task through the arm's read API. Returns the raw answer in the task's type."""
    tid = task["id"]
    if tid.startswith("owner-"):
        c = arm.get_component(tid[len("owner-"):], calls)
        return norm_scalar(c["owner"]) if c else None
    if tid.startswith("system-"):
        c = arm.get_component(tid[len("system-"):], calls)
        return norm_scalar(c["system"]) if c else None
    if tid.startswith("count-"):
        return len(arm.owned(tid[len("count-"):], calls))
    if tid.startswith("list-"):
        return sorted(arm.owned(tid[len("list-"):], calls))
    if tid.startswith("deprecated-") and tid != "deprecated-total":
        g = tid[len("deprecated-"):]
        comps = {c["name"]: c for c in arm.all_components(calls)}
        return sorted(c for c in arm.owned(g, calls)
                      if comps.get(c, {}).get("lifecycle") == "deprecated")
    if tid.startswith("cosystem-"):
        c = tid[len("cosystem-"):]
        comp = arm.get_component(c, calls)
        if not comp:
            return []
        s = norm_scalar(comp["system"])
        return sorted(x for x in arm.in_system(s, calls) if x != c)
    if tid.startswith("sysowners-"):
        c = tid[len("sysowners-"):]
        comp = arm.get_component(c, calls)
        if not comp:
            return []
        s = norm_scalar(comp["system"])
        members = arm.in_system(s, calls)
        allc = {x["name"]: x for x in arm.all_components(calls)}
        return sorted({allc[m]["owner"] for m in members if m in allc})
    if tid.startswith("present-"):
        return arm.get_component(tid[len("present-"):], calls) is not None
    if tid == "total":
        return len(arm.all_components(calls))
    if tid == "top-owner":
        from collections import Counter
        cnt = Counter(c["owner"] for c in arm.all_components(calls))
        return max(cnt.items(), key=lambda kv: (kv[1], kv[0]))[0] if cnt else ""
    if tid == "deprecated-total":
        return sum(1 for c in arm.all_components(calls) if c["lifecycle"] == "deprecated")
    if tid == "orphans":
        groups = set(arm.all_group_names(calls))
        return sorted(c["name"] for c in arm.all_components(calls) if c["owner"] not in groups)
    if tid.startswith("members-"):
        return sorted(arm.group_members(tid[len("members-"):], calls) or [])
    if tid.startswith("teams-"):
        return sorted(arm.user_teams(tid[len("teams-"):], calls))
    if tid.startswith("member-"):
        _, p, g = tid.split("-")
        return p in (arm.group_members(g, calls) or [])
    if tid.startswith("canview-"):
        return "UNSUPPORTED"  # ReBAC per-user probe handled separately
    return "UNKNOWN-TASK"


def grade(task, got):
    exp = task["answer"]
    if got == "UNSUPPORTED":
        return None
    if task["type"] == "set":
        return sorted(got) == sorted(exp)
    if task["type"] == "scalar":
        return norm_scalar(got) == norm_scalar(exp)
    return got == exp


def main():
    which = sys.argv[1]
    week = Path(sys.argv[2])
    out = Path(sys.argv[3])
    arm = {"seikika": SeikikaDU, "backstage": BackstageDU}[which]()
    arm.log = open(out.with_suffix(".log"), "w")
    org = load_org(week)
    tlist = build_tasks(org)
    n = len(org["components"])
    proc = arm.start(week)
    results = []
    try:
        if not measure.wait(arm.ready, 300, proc):
            raise SystemExit(f"{which}: not ready")
        arm.load(week)
        if not measure.wait(lambda: arm.loaded(n), 900):
            raise SystemExit(f"{which}: catalog not fully readable")
        time.sleep(1)
        for task in tlist:
            calls = Calls(measure.get)
            t0 = time.monotonic()
            try:
                got = answer(arm, task, calls)
                err = None
            except Exception as e:  # record the failure, don't abort the suite
                got, err = "ERROR", repr(e)
            ms = round((time.monotonic() - t0) * 1000, 1)
            correct = grade(task, got) if err is None else False
            results.append({"id": task["id"], "role": task["role"], "type": task["type"],
                            "expected": task["answer"], "got": got, "correct": correct,
                            "ms": ms, "calls": calls.n, "error": err})
    finally:
        measure.kill_tree(proc.pid)
        proc.wait()
    graded = [r for r in results if r["correct"] is not None]
    summary = {"arm": which, "week": week.name, "components": n,
               "tasks": len(results), "graded": len(graded),
               "correct": sum(1 for r in graded if r["correct"]),
               "wrong": sum(1 for r in graded if not r["correct"]),
               "results": results}
    out.write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: v for k, v in summary.items() if k != "results"}))


if __name__ == "__main__":
    main()
