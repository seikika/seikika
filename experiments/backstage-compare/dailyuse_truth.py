#!/usr/bin/env python3
"""Ground truth for the daily-use benchmark. Reads a week's org.json (written by dailyuse_gen.py)
and produces the role task suite with canonical answers, computed straight from the org model so
the grader never trusts either product to describe itself.

A task is {id, role, question, type, answer}. type is one of:
  scalar  a single string (e.g. an owner team)        answer: "g3"
  count   a non-negative integer                       answer: 7
  set     an unordered set of strings                  answer: ["c3","c15"]
  bool    yes/no                                        answer: true

Usage: dailyuse_truth.py <week-dir> [out.json]  (prints the task list)."""
import json
import sys
from collections import Counter
from pathlib import Path


def load(week_dir):
    return json.loads((Path(week_dir) / "org.json").read_text())


def owned_by(org, team):
    return sorted(c for c, d in org["components"].items() if d["owner"] == team)


def in_system(org, system):
    return sorted(c for c, d in org["components"].items() if d["system"] == system)


def tasks(org):
    comps = org["components"]
    groups = set(org["groups"])
    out = []

    def add(role, qid, question, typ, answer):
        out.append({"id": qid, "role": role, "question": question, "type": typ,
                    "answer": answer})

    # --- new joiner: find your bearings ---
    for c in ("c15", "c40", "c59"):
        if c in comps:
            add("new_joiner", f"owner-{c}", f"Which team owns component {c}?",
                "scalar", comps[c]["owner"])
    add("new_joiner", "count-g3", "How many components does team g3 own?",
        "count", len(owned_by(org, "g3")))
    for c in ("c15", "c40"):
        if c in comps:
            add("new_joiner", f"system-{c}", f"Which system is component {c} in?",
                "scalar", comps[c]["system"])

    # --- service owner: manage your team's fleet ---
    add("service_owner", "list-g7", "List every component owned by team g7.",
        "set", owned_by(org, "g7"))
    add("service_owner", "deprecated-g2",
        "Which components owned by team g2 are deprecated?",
        "set", sorted(c for c in owned_by(org, "g2") if comps[c]["lifecycle"] == "deprecated"))
    add("service_owner", "list-g3", "List every component owned by team g3.",
        "set", owned_by(org, "g3"))

    # --- on-call: understand coupling and what still exists ---
    for c in ("c15", "c40"):
        if c in comps:
            sys_ = comps[c]["system"]
            neigh = sorted(x for x in in_system(org, sys_) if x != c)
            add("on_call", f"cosystem-{c}",
                f"Which other components are in the same system as {c}?", "set", neigh)
            owners = sorted({comps[x]["owner"] for x in in_system(org, sys_)})
            add("on_call", f"sysowners-{c}",
                f"Which teams own components in {c}'s system?", "set", owners)
    for c in ("c3", "c40"):  # c3 is retired in week2; c40 survives
        add("on_call", f"present-{c}", f"Is component {c} present in the catalog?",
            "bool", c in comps)

    # --- platform engineer: the whole estate ---
    add("platform_eng", "total", "How many components are in the catalog?",
        "count", len(comps))
    counts = Counter(d["owner"] for d in comps.values())
    top = max(counts.items(), key=lambda kv: (kv[1], kv[0]))[0] if counts else ""
    add("platform_eng", "top-owner", "Which team owns the most components?", "scalar", top)
    add("platform_eng", "deprecated-total",
        "How many components in the whole catalog are deprecated?",
        "count", sum(1 for d in comps.values() if d["lifecycle"] == "deprecated"))
    orphans = sorted(c for c, d in comps.items() if d["owner"] not in groups)
    add("platform_eng", "orphans",
        "List components whose owning team no longer exists in the catalog.", "set", orphans)

    # --- security reviewer: who can reach what ---
    members = {}
    for u, teams in org["users"].items():
        for t in teams:
            members.setdefault(t, []).append(u)
    add("security_reviewer", "members-g3", "Who is a member of team g3?",
        "set", sorted(members.get("g3", [])))
    add("security_reviewer", "teams-p0", "Which teams is person p0 a member of?",
        "set", sorted(org["users"].get("p0", [])))
    add("security_reviewer", "member-p0-g5",
        "Is person p0 a member of team g5?",
        "bool", "g5" in org["users"].get("p0", []))
    # ReBAC detail-visibility: can p0 view details of a component owned by g5?
    g5_comp = next((c for c, d in comps.items() if d["owner"] == "g5"), None)
    if g5_comp:
        can = "g5" in org["users"].get("p0", [])
        add("security_reviewer", f"canview-p0-{g5_comp}",
            f"Can person p0 view the owner-only details of component {g5_comp}?",
            "bool", can)
    return out


def main():
    org = load(sys.argv[1])
    t = tasks(org)
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(json.dumps(t, indent=2) + "\n")
    print(json.dumps(t, indent=2))
    sys.stderr.write(f"{len(t)} tasks\n")


if __name__ == "__main__":
    main()
