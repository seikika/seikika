#!/usr/bin/env python3
"""Round 2, channel A: per-user access. People sign in as themselves and ask for a component's
owner-only scorecard details. Seikika gates this with the OpenFGA model + scorecard facets
(summary: public, details: owner): everyone signed in sees the scorecard LEVEL, only a member of the
owning team (or a portal admin) sees the rule OUTCOMES/evidence; a non-owner gets
`{"redacted": true, "requires": "can_view_details"}`.

For each week this mints a per-user token (`seikika token create --user user:pX`) for a sample of
people and, for each, reads the scorecards of a component their team OWNS (expect visible) and one it
does NOT own (expect redacted), then checks the product's decision against ground truth
(member-of-owner ⇒ visible). The week-3 access change (people move teams) must flip their access.

Usage: dailyuse_access.py <week-dir> <out.json>   (Seikika arm; NO -I — imports measure)

Backstage has no per-field scorecard-facet concept and the bench has no per-user permission policy
wired, so the Backstage side is reported qualitatively in the write-up, not graded here (stated in
the Round-2 pre-registration)."""
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

import measure
from dailyuse import SeikikaDU
from dailyuse_truth import load as load_org

# The people probed each week: a fixed sample plus everyone who moves teams in week 3.
SAMPLE = ["p0", "p3", "p8", "p20", "p47", "p1", "p5"]


def owner_of(org, comp):
    return org["components"][comp]["owner"]


def comps_by_owner(org):
    out = {}
    for c, d in org["components"].items():
        out.setdefault(d["owner"], []).append(c)
    return out


def probes_for(org):
    """For each sampled person: one component owned by a team they're in (expect visible) and one
    owned by a team they're not in (expect redacted)."""
    members = {u: set(t) for u, t in org["users"].items()}
    by_owner = comps_by_owner(org)
    groups = set(org["groups"])
    out = []
    for u in SAMPLE:
        if u not in members:
            continue
        teams = members[u]
        owned = sorted(c for t in teams for c in by_owner.get(t, []))
        notowned = sorted(c for g, cs in by_owner.items() if g not in teams and g in groups
                          for c in cs)
        if owned:
            out.append({"user": u, "component": owned[0], "ownerTeam": owner_of(org, owned[0]),
                        "userTeams": sorted(teams), "expect": "visible"})
        if notowned:
            out.append({"user": u, "component": notowned[0], "ownerTeam": owner_of(org, notowned[0]),
                        "userTeams": sorted(teams), "expect": "redacted"})
    return out


def mint(seikika, db, user):
    out = subprocess.run([seikika, "token", "create", "--user", user, "--database-url", db,
                          "--scope", "read"], capture_output=True, text=True)
    m = re.search(r"(tbx_[A-Za-z0-9_\-]+)", out.stdout + out.stderr)
    if not m:
        raise SystemExit(f"could not mint token for {user}: {out.stdout} {out.stderr}")
    return m.group(1)


def read_scorecard(base, comp, token):
    """Return 'visible' (rule outcomes present), 'redacted' (facet-gated), or an error string."""
    url = f"{base}/v1/entities/component%3A{comp}/scorecards"
    req = urllib.request.Request(url, headers={"authorization": f"Bearer {token}"})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            body = json.loads(r.read())
    except urllib.error.HTTPError as e:
        if e.code == 403:
            return "denied"
        return f"http-{e.code}"
    card = body.get("scorecards", {}).get("health", {})
    rules = card.get("rules", {})
    if not card:
        return "no-level"  # could not even see the summary
    if rules.get("redacted") is True:
        return "redacted"
    if any(isinstance(v, dict) and "outcome" in v for v in rules.values()):
        return "visible"
    return f"unexpected:{json.dumps(rules)[:60]}"


def main():
    week = Path(sys.argv[1])
    out = Path(sys.argv[2])
    seikika = os.environ.get("SEIKIKA", str(measure.SEIKIKA))
    org = load_org(week)
    n = len(org["components"])
    probes = probes_for(org)
    arm = SeikikaDU()
    arm.log = open(out.with_suffix(".log"), "w")
    proc = arm.start(week)
    db = measure.PG + "/bench_seikika"
    results = []
    try:
        if not measure.wait(arm.ready, 300, proc):
            raise SystemExit("seikika: not ready")
        arm.load(week)
        if not measure.wait(lambda: arm.loaded(n), 900):
            raise SystemExit("seikika: catalog not readable")
        time.sleep(2)
        tokens = {}
        for pr in probes:
            u = pr["user"]
            if u not in tokens:
                tokens[u] = mint(seikika, db, f"user:{u}")
            got = read_scorecard(arm.base, pr["component"], tokens[u])
            # A level is the public summary; both expectations require the level to be visible.
            correct = (got == pr["expect"])
            results.append({**pr, "got": got, "correct": correct})
    finally:
        measure.kill_tree(proc.pid)
        proc.wait()
    summary = {"arm": "seikika", "week": week.name, "probes": len(results),
               "correct": sum(1 for r in results if r["correct"]),
               "wrong": sum(1 for r in results if not r["correct"]), "results": results}
    out.write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: v for k, v in summary.items() if k != "results"}))


if __name__ == "__main__":
    main()
