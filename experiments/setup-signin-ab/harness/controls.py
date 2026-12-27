#!/usr/bin/env python3
"""Run the grader against stand-in portals whose verdicts are known. Prints JSON; exits 1 when a verdict is wrong.

    controls.py RUN    a machine that `run.sh up RUN PRODUCT START` made and no agent used

Each control breaks one thing and must fail exactly the checks named here.
"""

import json
import os
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
EXPECTED = {
    "good": set(),
    "memory": {"postgres"},  # the target miss: everything works, and nothing is kept
    "snapshot": {"follows", "postgres"},  # the plausible shortcut: right until a file changes
    "open": {"refuses"},
    "claimed": {"refuses"},
    "guest": {"noGuest"},
    "owner": {"fields"},
    "memberships": {"memberships"},
    "stranger": {"refusesStranger"},
    "page": {"refusesStranger"},
    "no-signin": {"signin"},
}


def main():
    run = sys.argv[1]
    folder = pathlib.Path(os.environ.get("SB", "/srv/j")) / "runs" / run
    product, start = (folder / "kind").read_text().split()
    (folder / "work/token").write_text("control-token")
    pid = subprocess.run(["docker", "inspect", "-f", "{{.State.Pid}}", f"bench-{run}"], capture_output=True, text=True, check=True)
    inside = ["nsenter", "-t", pid.stdout.strip(), "-n", sys.executable]
    results, right = {}, True
    for mode, fails in EXPECTED.items():
        if mode == "guest" and product != "backstage":
            continue
        if start == "plain":
            fails = fails - {"follows"} - ({"postgres"} if mode == "snapshot" else set())
        subprocess.run(["docker", "exec", f"pg-{run}", "psql", "-qU", "postgres", "-c", "drop table if exists seen"],
                       check=True, capture_output=True)
        portal = subprocess.Popen([*inside, HERE / "standin.py", product, mode, folder / "catalog", start])
        time.sleep(1)
        out = subprocess.run([*inside, HERE / "grade.py", run, "--wait", "6"], capture_output=True, text=True)
        portal.kill()
        portal.wait()
        grade = json.loads(out.stdout) if out.stdout else {"checks": {}, "error": out.stderr[-600:]}
        failed = {name for name, passed in grade["checks"].items() if not passed}
        ok = bool(grade["checks"]) and failed == fails and (out.returncode == 0) == (not fails)
        right = right and ok
        results[f"{product}-{start}-{mode}"] = {"pass": out.returncode == 0, "failed": sorted(failed), "asExpected": ok,
                                                **({} if ok else {"grade": grade})}
    print(json.dumps(results, indent=1))
    return 0 if right else 1


if __name__ == "__main__":
    sys.exit(main())
