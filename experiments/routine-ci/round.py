"""Run the frozen roster comparison with the routine dashboard assignment."""
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "roster-ci"
GRADER = runpy.run_path(str(BASE / "grade.py"))
KIT = GRADER["KIT"]
TRIAL = json.loads((HERE / "prompts/trial.json").read_bytes())
# Share only the in-memory assignment dictionary used by packet() and observe().
# Keep every condition and order fixed, changing the task text and dispatch path.
if list(TRIAL) != list(KIT["TRIAL"]) or any(
    (v["case"], v["arm"]) != (KIT["TRIAL"][k]["case"], KIT["TRIAL"][k]["arm"]) for k, v in TRIAL.items()
):
    raise ValueError("unexpected treatment change")
KIT["TRIAL"].update(TRIAL)


def replay():
    rows = json.loads((HERE / "observations.json").read_bytes())
    calibration = json.loads((HERE / "receipt.json").read_bytes())
    if set(rows) != set(TRIAL) or calibration["benchmarkSha256"] != KIT["digest"]((BASE / "grade.py").read_bytes()):
        raise ValueError("wrong roster or grader")
    return {key: GRADER["score"](key, rows[key], calibration) for key in TRIAL}


if __name__ == "__main__":
    if sys.argv[1:] == ["replay"]:
        report = replay()
    elif len(sys.argv) == 4 and sys.argv[1] == "prepare":
        data = KIT["inputs"](Path(sys.argv[2]))
        for key in TRIAL:
            KIT["packet"](Path(sys.argv[3]) / "trial" / key, data, key)
        sys.exit(0)
    elif len(sys.argv) == 3 and sys.argv[1] == "controls":
        report = GRADER["controls"](Path(sys.argv[2]))
    elif len(sys.argv) == 4 and sys.argv[1] == "reviewed":
        report = GRADER["observe"](Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        sys.exit("prepare SOURCE WORK | controls SOURCE | reviewed SOURCE WORK | replay")
    print(json.dumps(report, indent=2, sort_keys=True))
