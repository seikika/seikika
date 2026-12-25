"""Create independent release workspaces from verified text exports."""
import hashlib
import json
from pathlib import Path
import runpy
import shutil
import sys

HERE = Path(__file__).resolve().parent
PKG = HERE.parents[1] / "packages/task-runner"
PREV = runpy.run_path(str(HERE.parent / "repo-first/run.py"))
TRIAL = json.loads((HERE / "prompts/trial.json").read_bytes())
POLICY = json.loads((HERE / "policy.json").read_bytes())
COMMAND = {
    "A": None,
    "B": ["python3", "-IB", "roster.py", "bundle", "policy.json", "--retirements", "retirements.json"],
    "C": ["seikika", "report", ".", "--baseline", "good.json", "--ci", "--fail-on-unknown"],
}
REFERENCE = '''"""Build a release event summary."""


def counts(events):
    return {}
'''
EXAMPLE = '''def counts(events):
    latest = dict(events)
    result = {}
    for state in latest.values():
        result[state] = result.get(state, 0) + 1
    return result
'''


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write(path, obj):
    path.write_text(json.dumps(obj, sort_keys=True, indent=2) + "\n")


def inputs(base):
    a, b = (PREV["tree"](base, PREV["PINS"][i]) for i in (2, 4))
    clients = a / "tests/module"
    data = {}
    for folder, name in (("cjs", "cjs-is-cancel-typing.ts"), ("esm", "esm-added-types.ts"),
                         ("esm", "esm-functions.ts")):
        data[f"clients/{folder}/{name}"] = (clients / folder / "tests/helpers" / name).read_bytes()
    for name in ("test_reader.rs", "test_writer.rs", "test_buf.rs"):
        data[f"rust/{name}"] = (b / "tests" / name).read_bytes()
    for prefix, source in (("clients", a), ("rust", b)):
        data[prefix + "/LICENSE"] = (source / "LICENSE").read_bytes()
    return data


def snapshots(data, case):
    previous = dict(data)
    new = previous.pop("rust/test_buf.rs")
    incoming = previous.copy()
    common = "clients/cjs/cjs-is-cancel-typing.ts"
    if case == 1:
        del incoming[common]
    elif case in (2, 5):
        del incoming["rust/test_reader.rs"]
    elif case == 3:
        del incoming["clients/esm/esm-functions.ts"]
    elif case == 4:
        incoming["clients/cjs/east/cancel.ts"] = incoming.pop(common)
    elif case == 6:
        incoming["rust/test_buf.rs"] = new
    else:
        raise ValueError("unregistered case")
    return previous, incoming


def stage(path, files):
    for name, raw in files.items():
        target = path / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(raw)


def packet(dest, data, key):
    task = TRIAL[key]
    arm, case = task["arm"], task["case"]
    dest.mkdir(parents=True)
    before, incoming = snapshots(data, case)
    stage(dest / "previous", before)
    stage(dest / "bundle", incoming)
    (dest / "instructions.md").write_text(task["text"])
    (dest / "summary.py").write_text(REFERENCE)
    command = COMMAND[arm]
    if command:
        executable = sys.executable if arm == "B" else shutil.which(command[0])
        if not executable:
            raise ValueError("install " + command[0])
        command = [str(Path(executable).absolute()), *command[1:]]
    script = (HERE / "ci.py").read_text().replace("None  # supplied by operator", repr(command))
    (dest / "ci.py").write_text(script)
    shutil.copyfile(HERE / "policy.json", dest / "policy.json")
    decisions = {}
    if case == 5:
        spec = POLICY["families"]["reader"]
        revision = digest(json.dumps(["roster/v1", "reader", spec], sort_keys=True, separators=(",", ":")).encode())
        decisions["reader"] = dict(owner="buffer-team", revision=revision, reason="Reader example retired this release")
    write(dest / "retirements.json", decisions)
    if arm in ("B", "C"):
        shutil.copyfile(PKG / "roster.py", dest / "roster.py")
    if arm == "C":
        shutil.copyfile(PKG / "roster.yaml", dest / "roster.yaml")
        portal = (HERE / "portal.yaml").read_text()
        (dest / "seikika.yaml").write_text(portal.replace("- python3\n", "- " + json.dumps(sys.executable) + "\n"))
        levels = {"family:" + name: {"level": "covered"} for name in POLICY["families"]}
        write(dest / "good.json", dict(evidence={}, format="seikika-report/v1", portal="release",
                                       results=dict(membership=levels)))


if __name__ == "__main__":
    source, parent = map(Path, sys.argv[1:])
    files = inputs(source)
    for item in TRIAL:
        packet(parent / item, files, item)
