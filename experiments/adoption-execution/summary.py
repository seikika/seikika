"""Regrade the observations without invoking Seikika or trusting stored grades."""

import json
import sys
from collections import Counter
from pathlib import Path

from grade import alarm, FAULTS, CLEAN, HERE

ARMS = ("bronze", "silver", "silver-full", "gold-one", "gold-full", "gold-sync")


def summary(data):
    assert set(data) == {
        "dtolnay/anyhow",
        "sindresorhus/ky",
        "BurntSushi/ripgrep",
        "napi-rs/node-rs",
    }
    for arm in ARMS:
        counts = Counter()
        for repo, tree in data.items():
            assert set(tree["arms"]) == set(ARMS)
            panel = tree["arms"][arm]
            before = panel["before"]
            assert before["level"] == arm.split("-")[0]
            assert set(panel["cases"]) == set(FAULTS + CLEAN)
            counts["ids"] += len(panel["roster"])
            for name, case in panel["cases"].items():
                after = case["after"]
                assert after["exit"] == int(bool(after["missing"] or after["skipped"]))
                hit = alarm(name, case["path"], before, after)
                counts[name] += int(hit)
                counts["faults" if name in FAULTS else "alerts"] += int(hit)
                counts["writes"] += int(bool(case["enrolled"] or case["retired"]))
                counts["edits"] += len(case["enrolled"]) + len(case["retired"])
                roster = (set(panel["roster"]) | set(case["enrolled"])) - set(
                    case["retired"]
                )
                counts["unlisted"] += len(set(case["added"]) - roster)
                counts["stale"] += len(set(case["removed"]) & roster)
                if name in FAULTS:
                    counts[repo] += int(hit)
                    counts["reminders"] += int(
                        before["execution"] == "pass" and after["execution"] == "fail"
                    )
        yield arm, dict(counts)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "observations.json"
    print(json.dumps(dict(summary(json.loads(path.read_text()))), indent=2))
