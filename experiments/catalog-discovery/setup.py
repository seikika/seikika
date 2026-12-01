"""Provision neutral read-only desk commands over two independently prepared checkout paths."""
import argparse
import json
from pathlib import Path
import shlex

ORDER = [("L","plain"),("R","plus"),("R","plain"),("L","plus"),
         ("R","plain"),("L","plus"),("L","plain"),("R","plus")]
KEYS = ["zinnia","anise","fennel","aster","clover","dill","tansy","lily"]

def setup(out, left, right, cli):
    out.mkdir()
    (out/"logs").mkdir()
    for mode in ["plain","plus"]:
        folder = out/mode
        folder.mkdir()
        (folder/"seikika").symlink_to(cli.resolve())
    wrapper = out/"plus/catalog-evidence"
    pilot = Path(__file__).resolve().parents[1]/"catalog-advice/pilot.py"
    wrapper.write_text("#!/bin/sh\nexec python3 " + shlex.quote(str(pilot)) +
                       ' --repo . --portal .seikika --scope-package packages/meta-scoring'
                       ' --reviews .seikika/assessments --cli seikika "$@"\n')
    wrapper.chmod(0o755)
    configs={}
    for key,(case,mode) in zip(KEYS,ORDER):
        configs[key]={"repo":str((left if case=="L" else right).resolve()),"tools":mode,"case":case}
        (out/"logs"/(key+".jsonl")).touch()
    (out/"sessions.json").write_text(json.dumps(configs,indent=2))

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for name in ["out","left","right","cli"]: p.add_argument(name,type=Path)
    a=p.parse_args()
    setup(a.out,a.left,a.right,a.cli)
