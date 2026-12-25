"""Grade a witnessed flip or a new, correctly attributed report finding."""

import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def killed(flip, outcomes):
    return flip and any(outcome == "false" for outcome in outcomes)


def verdict(group):
    for suite in group:
        if killed(bool(suite["flips"]), [f[0] for f in suite["failures"]]):
            return "killed"
    return "survived" if any(s["flips"] for s in group) else "unwitnessed"


def detected(before, after, targets):
    return bool((set(after) - set(before)) & set(targets))


def calibrate():
    target = "file-size/file-size:src/main.rs/within-limit"
    other = "file-size/file-size:src/other.rs/within-limit"
    controls = {
        "crossSet": verdict(
            [
                {"flips": [], "failures": [["false"]]},
                {"flips": ["subject"], "failures": []},
            ]
        )
        == "killed",
        "flip": killed(True, ["false"]),
        "survivor": killed(True, []),
        "error": killed(True, ["error"]),
        "unwitnessed": killed(False, ["false"]),
        "new": detected([other], [target, other], [target]),
        "stale": detected([target], [target], [target]),
        "wrong": detected([], [other], [target]),
        "benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }
    (HERE / "controls.json").write_text(json.dumps(controls, indent=2) + "\n")


if __name__ == "__main__":
    calibrate()


def mutations(source, output):
    import csv

    seen = set()
    with output.open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(
            [
                "card",
                "rule",
                "operator",
                "check",
                "default",
                "full",
                "witnesses",
                "kills",
                "errors",
            ]
        )
        for line in source:
            row = json.loads(line)
            key = row["card"], row["rule"], row["op"]
            assert key not in seen
            seen.add(key)
            sets = row["sets"]
            assert [s["set"] for s in sets] == ["", "handoff", "release"]

            def labels(predicate):
                return "|".join(s["set"] or "default" for s in sets if predicate(s))

            writer.writerow(
                [
                    *key,
                    row["check"],
                    verdict(sets[:1]),
                    verdict(sets),
                    labels(lambda s: s["flips"]),
                    labels(lambda s: any(f[0] == "false" for f in s["failures"])),
                    labels(lambda s: any(f[0] == "error" for f in s["failures"])),
                ]
            )
    assert len({c for c, r, op in seen}) == 82
    for op in ("true", "false"):
        assert sum(k[2] == op for k in seen) == 396
    assert sum(k[2] == "edge" for k in seen) == 42 and len(seen) == 834
