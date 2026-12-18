"""Replay the locked versions against the independent judgments."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from grade import HERE, SAMPLE, controls, score

PIN = "115c03afe77d40df3a95dc84fb642b58974c50e8"


def predict():
    # Use native publication from the locked build, with no access to judgments.
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp)/"source.tar"
        subprocess.run(["git", "archive", "-o", str(archive), PIN, "examples/cncf-portfolio", "openclausespec"],
                       cwd=HERE.parents[1], check=True)
        subprocess.run(["tar", "xf", str(archive)], cwd=tmp, check=True)
        root = Path(tmp)/"examples/cncf-portfolio"
        subprocess.run([sys.executable, "build.py", tmp+"/out"], cwd=root, check=True)
        report = json.loads((Path(tmp)/"out/data.js").read_text().removeprefix("window.study=").removesuffix(";\n"))
        by_id = {p.get("id"): p for p in report["projects"]}
        result = {"direct": {}, "linked": {}}
        for r in SAMPLE:
            row = by_id[r["id"]]
            if row["sha"] != r["sha"] or row["repo"] != r["repo"]:
                raise ValueError("Identity mismatch")
            for arm, field in (("direct", "direct"), ("linked", "decisions")):
                result[arm][r["repo"]] = dict(sha=row["sha"], **row["guide"][field][r["lang"]])
        return result


if __name__ == "__main__":
    if controls() != json.loads((HERE/"receipt.json").read_text()):
        raise ValueError("Control receipt changed")
    if sys.argv[1:] == ["predict"]:
        output = predict()
        raw = (json.dumps(output,sort_keys=True,indent=2)+"\n").encode()
        path = HERE/"predictions.json"
        if path.exists() and path.read_bytes() != raw:
            raise ValueError("Reproduction failed")
        path.write_bytes(raw)
        print(sha256(raw).hexdigest())
    else:
        frozen = json.loads((HERE/"predictions.json").read_text())
        labels = json.loads((HERE/"judgments.json").read_text())
        results = {s:{k:score(s,labels,v) for k,v in frozen.items()} for s in ("calibration","holdout")}
        print(json.dumps(results,indent=2,sort_keys=True))
