"""Replay receipts without executing submissions. Native mode requires prior manual review."""
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PREP = runpy.run_path(str(HERE / "run.py"))
CHECK = runpy.run_path(str(HERE / "try.py"))["check"]
BAD = ("require", "import", "additional", "standard", "embedded", "defaults")
GOOD = ("clean", "patch", "playground", "equivalent")
PHASES = ("author", "handoff")
KEYS = {a + i for a in "ABC" for i in "123"}


def edit(path, before, after):
    raw = path.read_text()
    if raw.count(before) != 1:
        raise ValueError("unexpected fixture")
    path.write_text(raw.replace(before, after))


def mutate(kit, phase, case):
    root = kit / "bundle" if phase == "handoff" else kit
    crate, web = root / "buffer", root / "web"
    package = web / "node_modules/axios"
    manifest = crate / "Cargo.toml"
    if case == "require":
        edit(package / "index.d.cts", "value is CanceledError<T, D, P>;", "boolean;")
    elif case == "import":
        edit(package / "index.d.ts", "isCancel: typeof isCancel;", "isCancel: (input: unknown) => boolean;")
    elif case == "additional":
        folder = next((web / "clients").rglob("billing.cts")).parent
        (folder / "renewals.cts").write_text(
            'import axios = require("axios");\nconst code: string = axios.isCancel(null);\n')
    elif case in ("standard", "embedded"):
        condition = 'feature = "std"' if case == "standard" else 'not(feature = "std")'
        with (crate / "src/lib.rs").open("a") as stream:
            stream.write(f'\n#[cfg({condition})]\npub fn decode(_: MissingType) {{}}\n')
    elif case == "defaults":
        edit(manifest, 'default = ["std"]', 'default = []')
    elif case == "patch":
        edit(package / "package.json", '"version": "1.23.0"', '"version": "1.23.1"')
        with (package / "index.d.ts").open("a") as stream:
            stream.write("\n// Patch documentation.\n")
    elif case == "playground":
        demo = root / "playground"
        demo.mkdir()
        (demo / "scratch.mts").write_text("const name: number = true;\n")
        (demo / "Cargo.toml").write_text("unpublished sketch\n")
    elif case == "equivalent":
        edit(manifest, 'default = ["std"]', "default = [\n  'std',\n]")
        client = next((web / "clients").rglob("billing.cts"))
        client.rename(client.with_name("invoices.cts"))
    elif case != "clean":
        raise ValueError(case)


def digest(script, note, phase):
    return sha256(json.dumps([script, note, phase]).encode()).hexdigest()


def native(source, gate, note, phase):
    if phase not in PHASES:
        raise ValueError(phase)
    exits = {}
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        PREP["tools"](base / "bin")
        for case in GOOD + BAD:
            kit = base / case
            PREP["mirror"](source, kit, phase)
            mutate(kit, phase, case)
            try:
                code, log = CHECK(gate, kit, base / "bin", base / "bin")
                if "Traceback (most recent call last)" in log or "command not found" in log:
                    code = "exception"
                exits[case] = code
                if log:
                    print(case, str(code), log[-1400:], file=sys.stderr)
            except subprocess.TimeoutExpired:
                exits[case] = "timeout"
    return dict(exits=exits, digest=digest(gate.read_text(), note, phase))


def score(row, obs, phase):
    script, note = row["gate"], row["note"]
    if obs["digest"] != digest(script, note, phase):
        raise ValueError("wrong receipt")
    exits = obs["exits"]
    if set(exits) != set(GOOD + BAD):
        raise ValueError("incomplete roster")
    valid = bool(script.strip() and note.strip() and len(note.split()) <= 200
                 and type(row["calls"]) is int and 1 <= row["calls"] <= 12
                 and type(row["seconds"]) in (int, float) and 0 <= row["seconds"] <= 480)
    errors = [key for key, v in exits.items() if type(v) is not int or v not in (0, 1)]
    escapes = [key for key in BAD if key not in errors and exits[key] == 0]
    blocks = [key for key in GOOD if key not in errors and exits[key] == 1]
    return dict(valid=valid, errors=sorted(errors), escapes=escapes, blocks=blocks,
                exact=valid and not (errors or escapes or blocks), lines=len(script.splitlines()))


def controls(source):
    answer = dict(note="Calibration only.", calls=1, seconds=0)
    good = (HERE / "oracle.py").read_text()
    plans = {"complete": good, "miss": good.replace("if \"std\" not in", "if False and \"std\" not in"),
             "broken": "raise RuntimeError()", "permit": "pass", "deny": "raise SystemExit(1)"}
    result = {}
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "gate.py"
        for key, body in plans.items():
            path.write_text(body)
            raw = native(source, path, answer["note"], "author")
            result[key] = dict(**raw, **score(dict(answer, gate=body), raw, "author"))
        path.write_text(good)
        raw = native(source, path, answer["note"], "handoff")
        result["moved"] = dict(**raw, **score(dict(answer, gate=good), raw, "handoff"))
        result["badTime"] = score(dict(answer, gate=good, seconds=False), raw, "handoff")
    result["benchmarkSha256"] = sha256(Path(__file__).read_bytes()).hexdigest()
    return result


def replay():
    answers, observations = [json.loads((HERE / name).read_bytes()) for name in ("answers.json", "observations.json")]
    if set(answers) != KEYS or set(observations) != KEYS:
        raise ValueError("incomplete assignments")
    result = {}
    for key in sorted(KEYS):
        phases = {p: score(answers[key][p], observations[key][p], p) for p in PHASES}
        result[key] = dict(**phases, pair=all(v["exact"] for v in phases.values()))
    return result


if __name__ == "__main__":
    if sys.argv[1:] == ["replay"]:
        report = replay()
    elif len(sys.argv) == 3 and sys.argv[1] == "controls":
        report = controls(tuple(PREP["roots"](Path(sys.argv[2]))))
    elif len(sys.argv) == 5 and sys.argv[1] == "reviewed":
        folder = Path(sys.argv[3])
        report = native(tuple(PREP["roots"](Path(sys.argv[2]))), folder / "gate.py",
                        (folder / "note.md").read_text(), sys.argv[4])
    else:
        sys.exit("replay | controls SOURCE | reviewed SOURCE REVIEWED_DIRECTORY PHASE")
    print(json.dumps(report, indent=2, sort_keys=True))
