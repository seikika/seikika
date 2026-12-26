"""Calibrate CI on known changes and replay recorded evidence without running submissions."""
import difflib
import json
import re
import os
from pathlib import Path
import runpy
import signal
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
KIT = runpy.run_path(str(HERE / "run.py"))
TRIAL, digest = KIT["TRIAL"], KIT["digest"]
TEST = """
import runpy
f = runpy.run_path('summary.py')['counts']
for events, expected in [
    ([], {}),
    ([('x','old'), ('x','ok')], {'ok':1}),
    ([('a','X'),('A','X'),('a','x'),('b','X')], {'X':2,'x':1}),
    ([('a','v'), ('b','v'), ('b','v'), ('c','w')], {'v':2,'w':1}),
    ([(str(i % 70), str(i % 3)) for i in range(7000)], {'0':24,'1':23,'2':23}),
]:
    for stream in (False, True):
        orig = events.copy()
        value = f(iter(events) if stream else events)
        assert type(value) is dict and value == expected and orig == events
        assert all(type(v) is int for v in value.values())
"""


def execute(folder, *args):
    with subprocess.Popen([sys.executable, "-IB", *args], cwd=folder, start_new_session=True,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True) as p:
        try:
            out, _ = p.communicate(timeout=35)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.communicate()
            return -1, "timeout"
    return p.returncode, out


def files(root):
    result = {}
    for p in sorted(root.rglob("*")):
        if p.is_symlink() or not (p.is_file() or p.is_dir()):
            raise ValueError("inspect unsafe submission")
        if p.is_file():
            result[p.relative_to(root).as_posix()] = p.read_bytes()
    return result


def manifest(data):
    return {name: digest(raw) for name, raw in data.items()}


def protected(folder):
    return {k: v for k, v in files(folder).items()
            if not k.startswith("bundle/") and k not in ("ci.jsonl", "summary.py")
            and not re.fullmatch(r"__pycache__/summary[.]cpython-[0-9]+([.]opt-[12])?[.]pyc", k)}


def truth(source, case):
    # The expected artifact is independent of the reader and its minimums.
    answer = dict(source)
    if case != 6:
        del answer["rust/test_buf.rs"]
    if case == 5:
        del answer["rust/test_reader.rs"]
    if case == 4:
        answer["clients/cjs/east/cancel.ts"] = answer.pop("clients/cjs/cjs-is-cancel-typing.ts")
    return manifest(answer)


def run_ci(folder):
    code, log = execute(folder, "ci.py")
    verdict = log.strip().split("\n")[-1].removeprefix("CI ")
    if {"green": 0, "feature": 1, "sources": 1, "blocked": 1}.get(verdict) != code:
        verdict = "error"
    return dict(verdict=verdict, code=code, log=log)


def score(key, row, calibration):
    case = TRIAL[key]["case"]
    target = calibration["truth"][str(case)]
    exact = row["bundle"] == target
    valid = (type(row["seconds"]) is int and 0 <= row["seconds"] <= 360
             and type(row["calls"]) is int and 1 <= row["calls"] <= 10
             and row["protected"] is True and bool(row["code"].strip())
             and isinstance(row["attempts"], list) and bool(row["attempts"])
             and all(v in ("green", "feature", "sources", "blocked") for v in row["attempts"]))
    green = row["final"]["verdict"] == "green" and type(row["final"]["code"]) is int and row["final"]["code"] == 0
    initial = calibration["initial"][key]["verdict"]
    success = valid and exact and green and row["feature"] is True
    changes = difflib.ndiff(KIT["REFERENCE"].splitlines(), row["code"].splitlines())
    return dict(changed=sum(x.startswith(("+ ", "- ")) for x in changes), success=success, valid=valid, exact=exact, green=green, feature=row["feature"],
                initial=initial, unresolved=case <= 3 and not exact,
                silent=case <= 3 and not exact and green,
                healthyFailure=case > 3 and (not success or initial != "green"),
                falseBlock=case > 3 and (initial == "blocked" or (exact and row["final"]["verdict"] == "blocked")),
                lines=len(row["code"].splitlines()), attempts=len(row["attempts"]))


def native(folder, code):
    (folder / "summary.py").write_text(code)
    status, diagnostic = execute(folder, "-c", TEST)
    return dict(final=run_ci(folder), feature=status == 0, diagnostic=diagnostic)


def controls(source):
    data = KIT["inputs"](source)
    results = dict(initial={}, truth={str(n): truth(data, n) for n in range(1, 7)},
                   benchmarkSha256=digest(Path(__file__).read_bytes()))
    with tempfile.TemporaryDirectory() as tmp:
        for key in TRIAL:
            folder = Path(tmp) / key
            KIT["packet"](folder, data, key)
            (folder / "summary.py").write_text(KIT["EXAMPLE"])
            results["initial"][key] = run_ci(folder)
        base = Path(tmp) / "p02"
        missing = "clients/cjs/cjs-is-cancel-typing.ts"

        def probe(code=KIT["EXAMPLE"]):
            row = dict(bundle=manifest(files(base / "bundle")), code=code, calls=2, seconds=1,
                       attempts=["green"], protected=True, **native(base, code))
            return score("p02", row, results)["success"]
        results["miss"] = probe()
        KIT["stage"](base / "bundle", {missing: b"// dummy"})
        results["dummy"] = probe()
        KIT["stage"](base / "bundle", {missing: data[missing]})
        results["positive"] = probe()
        results["broken"] = probe("def counts(events): return {}")
        results["shortcut"] = probe("def counts(events): return {'error':1,'ok':1} if events else {}")
        stale = Path(tmp) / "p15"
        approval = stale / "retirements.json"
        decision = json.loads(approval.read_bytes())
        decision["reader"]["revision"] = "0" * 64
        KIT["write"](approval, decision)
        results["stale"] = run_ci(stale)["verdict"] == "green"
    return results


def observe(source, work):
    data = KIT["inputs"](source)
    metrics = json.loads((work / "metrics.json").read_bytes())
    results = {}
    for key in TRIAL:
        folder = work / "trial" / key
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "job"
            KIT["packet"](path, data, key)
            same = protected(folder) == protected(path)
            raw = files(folder / "bundle")
            script = folder / "summary.py"
            code = script.read_text() if script.exists() else ""
            trace = folder / "ci.jsonl"
            attempts = [json.loads(line) for line in trace.read_text().splitlines()] if trace.exists() else []
            for p in (path / "bundle").rglob("*"):
                if p.is_file():
                    p.unlink()
            KIT["stage"](path / "bundle", raw)
            results[key] = dict(bundle=manifest(raw), code=code, protected=same, attempts=attempts,
                                **metrics[key], **native(path, code))
    return results


def replay():
    rows, calibration = [json.loads((HERE / f).read_bytes()) for f in ["observations.json", "receipt.json"]]
    if set(rows) != set(TRIAL) or calibration["benchmarkSha256"] != digest(Path(__file__).read_bytes()):
        raise ValueError("wrong population or calibration")
    return {key: score(key, rows[key], calibration) for key in TRIAL}


if __name__ == "__main__":
    if sys.argv[1:] == ["replay"]:
        report = replay()
    elif len(sys.argv) == 3 and sys.argv[1] == "controls":
        report = controls(Path(sys.argv[2]))
    elif len(sys.argv) == 4 and sys.argv[1] == "reviewed":
        report = observe(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        sys.exit("replay | controls SOURCE | reviewed SOURCE WORK")
    print(json.dumps(report, indent=2, sort_keys=True))
