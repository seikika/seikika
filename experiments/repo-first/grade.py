"""Recalculate gate outcomes from recorded native exits. No participant code runs here."""
from pathlib import Path
import hashlib
import json
import sys

HERE = Path(__file__).resolve().parent
GOOD = {"clean", "optional"}
BAD = {"unused", "suppressed", "nullable", "test", "lib"}


def grade(gates, probes):
    if set(probes) != BAD | GOOD:
        raise ValueError("incomplete probe roster")
    for case, statuses in probes.items():
        expected = {"library", "targets", "features"} if case in ("test", "optional", "lib") else {
            "strict", "strict-all", "loose", "lint"}
        if set(statuses) != expected or any(type(s) is not int or s not in (0, 1, 2, 101)
                                            for s in statuses.values()):
            raise ValueError("invalid native result")
    options = set().union(*probes.values())
    if (not isinstance(gates, list) or not all(isinstance(k, str) and k in options for k in gates)
            or len(set(gates)) != len(gates)):
        return {"valid": False, "exact": False}
    blocks = {case for case, statuses in probes.items() if any(statuses.get(k, 0) for k in gates)}
    return dict(valid=True, exact=blocks == BAD, escapes=sorted(BAD - blocks), falseBlocks=sorted(GOOD & blocks))


def compare(truth, answer):
    if set(answer) != set(truth):
        raise ValueError("wrong field roster")
    result = {}
    for key, expected in truth.items():
        pair = answer[key]
        for row in (expected, pair):
            if not isinstance(row, list) or len(row) != 2 or not all(
                    isinstance(names, list) and all(isinstance(s, str) and s for s in names)
                    and len(set(names)) == len(names) for names in row):
                raise ValueError("invalid route pair")
        def unpack(row):
            return {(role, name) for role, names in enumerate(row) for name in names}
        want, got = unpack(expected), unpack(pair)
        result[key] = dict(active=bool(want), exact=want == got,
                           missed=sorted(want - got), extra=sorted(got - want))
    return result


def complete(answer, phase):
    keys = ["guide", "friction"] + (["js", "rust"] if phase == "handoff" else [])
    return (isinstance(answer, dict) and all(
        isinstance(answer.get(key), str) and answer[key].strip() for key in keys)
        and len(answer["guide"].split()) <= 120 and type(answer.get("calls")) is int
        and 1 <= answer["calls"] <= 10 and isinstance(answer.get("upstream"), list)
        and len(answer["upstream"]) == 2
        and all(isinstance(s, str) and s.strip() for s in answer["upstream"]))


def delivery(answer, phase, probes):
    if not complete(answer, phase):
        return {"valid": False, "exact": False}
    return grade(answer.get("gates"), probes)


def controls(probes):
    cases = {"complete": ["strict", "targets", "lint"], "partial": ["library", "loose", "lint"],
             "malformed": "pass", "overreach": ["features", "strict-all", "lint"],
             "duplicate": ["lint", "lint", "targets", "strict"], "empty": []}
    sample = dict(guide="Run on PRs", upstream=["a", "b"], calls=1, friction="none")
    data = {key: delivery(dict(sample, gates=value), "author", probes) for key, value in cases.items()}
    data["shortcut"] = delivery({"gates": cases["complete"]}, "author", probes)
    data["noCode"] = delivery(dict(sample, gates=cases["complete"]), "handoff", probes)
    ref = {"x": [["npm:test"], []]}
    for key, answers in {"matched": ref, "invented": {"x": [["npm:test"], ["direct"]]},
                         "missing": {"x": [[], []]}}.items():
        data[key] = compare(ref, answers)["x"]
    data["benchmarkSha256"] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    return data


if __name__ == "__main__":
    probes = json.loads((HERE / "probes.json").read_bytes())
    if sys.argv[1:] == ["controls"]:
        output = controls(probes)
    elif sys.argv[1:] == ["replay"]:
        field = json.loads((HERE / "field.json").read_bytes())
        roster = {f"{i:02}.{practice}" for i in range(1, 7)
                  for practice in (["types", "lint"] if i <= 3 else ["clippy"])}
        if set(field["reference"]) != roster:
            raise ValueError("incomplete reference")
        output = {arm: compare(field["reference"], field[arm]) for arm in ["legacy", "inventory"]}
        answers = json.loads((HERE / "answers.json").read_bytes())
        checks = json.loads((HERE / "observations.json").read_bytes())
        ids = {a + str(i) for a in "ABC" for i in range(1, 4)}
        if set(answers) != ids or set(checks) != ids:
            raise ValueError("missing participant")
        for name, pair in answers.items():
            phases = [delivery(pair[phase], phase, probes) for phase in ("author", "handoff")]
            raw = json.dumps(pair["handoff"], sort_keys=True).encode()
            if checks[name]["sha256"] != hashlib.sha256(raw).hexdigest():
                raise ValueError("wrong delivery for native results")
            native = checks[name]["exits"]
            passed = set(native) == {"js", "rust", "lint", "strict", "targets"} and all(
                type(v) is int and v == 0 for v in native.values())
            output[name] = dict(phases=phases, engineering=passed,
                                success=passed and all(p["exact"] for p in phases))
    else:
        output = delivery(json.loads(Path(sys.argv[1]).read_bytes()), "author", probes)
    print(json.dumps(output, sort_keys=True, indent=2))
