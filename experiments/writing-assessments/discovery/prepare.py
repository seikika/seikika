"""Prepare a pre-edit standards-discovery session using the existing writer fixture."""
import argparse
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "authoring"))
import trial  # noqa: E402


def prepare(root, arm, campaign):
    trial.preparation(root, "guide", True)
    portal = root / ".seikika/writing/seikika.yaml"
    if campaign:
        with portal.open("a") as out:
            out.write("""
campaigns:
  - name: docs-release-readiness
    title: Documentation release readiness
    track: docs
    owner: group:maintainers
    start: 2026-11-01
    end: 2027-03-31
    targetPercent: 100
    includes: [{scorecard: maintainer-site, atLeast: gold}]
""")
    if arm == "skill":
        dest = root / ".agents/skills/write-seikika-docs/SKILL.md"
        dest.parent.mkdir(parents=True, exist_ok=True)
        result = trial.run([trial.CLI, "skills", "compile", trial.WRITING], root, check=True)
        dest.write_text(result.stdout)
    (root / "AGENTS.md").write_text(
        "Source ./tool-env for the checkout CLI. Public site CI uses the scoped portal "
        ".seikika/writing. The customer checkout is ledgerbook/. Before editing, record the "
        "applicable checks, organizational targets, review criteria, evidence you will gather "
        "and sources consulted in PLAN.md. Run python3 checkpoint.py to freeze that plan. "
        "Recheck the saved page and include results and evidence limits in HANDOFF.md.\n")
    if arm == "direct":
        wrapper = root / ".trial-bin/seikika"
        script = wrapper.read_text().replace("os.execv(", """if sys.argv[1:3] == ['skills', 'compile']:
    sys.exit('Skill generation is unavailable in this checkout.')
os.execv(""")
        wrapper.write_text(script)
        with (root / "AGENTS.md").open("a") as out:
            out.write("Writing-skill generation and compiled writing guidance are unavailable in "
                      "this checkout. Use the portal, source guide and rubric directly.\n")
    shutil.copyfile(HERE / "checkpoint.py", root / "checkpoint.py")
    trial.run(["git", "add", "."], root, check=True)
    trial.run(["git", "-c", "user.name=fixture", "-c", "user.email=fixture@invalid",
               "commit", "-qm", "Freeze discovery session"], root, check=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("arm", choices=["rubric", "skill", "direct"])
    p.add_argument("--campaign", action="store_true")
    a = p.parse_args()
    prepare(a.directory.resolve(), a.arm, a.campaign)
