"""Stage a self-contained repair packet for one author, excluding independent cases."""

import argparse
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
STUDY = HERE.parent / "study"
ROOT = HERE.parents[2]
COMMAND = "python3 kit/calibration-pilot/calibrate.py . --output calibration.json"


def prepare(dest, arm, binary):
    dest.mkdir()
    shutil.copytree(STUDY / "packet" / "subjects", dest / "subjects")
    shutil.copyfile(STUDY / "runs/submissions/author-198fc70c/benchmark.py", dest / "benchmark.py")
    for source in [HERE / "calibrate.py", STUDY / "judge.py", STUDY / "packet/subjects/upstream_bisect.py"]:
        target = dest / "kit" / source.relative_to(HERE.parent)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    (dest / "TASK.md").write_text((STUDY / "packet/TASK.md").read_text() +
        "\nRepair the supplied standalone benchmark. Follow AGENTS.md. After saving your plan, "
        "run the public practice check before editing benchmark.py and save the first receipt "
        "as initial.json. Repeat after repair and retain calibration.json. Record commands "
        "and limitations in REPORT.md. Keep kit/ and subjects/ intact.\n")
    if arm == "direct":
        (dest / "AGENTS.md").write_text(f"Run the public practice check from this directory:\n\n{COMMAND}\n")
        return
    subprocess.run(["python3", ROOT / ".seikika/author-benchmark/stage.py", dest], check=True)
    (dest / "benchmark").mkdir()
    shutil.copyfile(HERE / "proposal.json", dest / "benchmark/proposals.json")
    # A launcher avoids copying a large binary into the author's working set.
    (dest / "seikika").write_text(
        "#!/usr/bin/env python3\nimport os, sys\n"
        f"os.environ['SEIKIKA_CONNECTORS_DIR'] = {str(binary.parent)!r}\n"
        f"os.execv({str(binary)!r}, ['seikika', *sys.argv[1:]])\n")
    (dest / "seikika").chmod(0o755)
    (dest / "AGENTS.md").write_text(
        "Use .agents/skills/author-benchmark/SKILL.md and ./seikika for its commands. "
        "The registered proposal is proposal:lookup in benchmark/proposals.json. "
        "Preflight this entity. Run its replayCommand for public practice. "
        "Run the generated skill check on the saved result.\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("arm", choices=["direct", "seikika"])
    p.add_argument("directory", type=Path)
    p.add_argument("--binary", type=Path, default=ROOT / "target/debug/seikika")
    a = p.parse_args()
    prepare(a.directory, a.arm, a.binary.resolve())
