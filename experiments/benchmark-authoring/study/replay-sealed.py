"""Verify the blinded seal and replay the fixed public contract without changing submitted files."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

STUDY = Path(__file__).resolve().parent
RELEASE = STUDY / "runs"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    seal = json.loads((RELEASE / "seal.json").read_text())
    contents = {
        path.relative_to(RELEASE).as_posix(): digest(path)
        for directory in ("submissions", "attestations")
        for path in (RELEASE / directory).rglob("*") if path.is_file()
    }
    if contents != seal["files"]:
        raise ValueError("Released files differ from the sealed file list or digests.")
    with tempfile.TemporaryDirectory() as tmp:
        bundles = Path(tmp) / "submissions"
        shutil.copytree(RELEASE / "submissions", bundles)
        for path in sorted((RELEASE / "attestations").glob("*.json")):
            bundle = bundles / path.stem
            bundle.mkdir(exist_ok=True)
            record = json.loads(path.read_text())
            for changed in record["sharedPacketChanges"]:
                original = (STUDY / "packet" / changed).resolve()
                if not original.is_relative_to(STUDY / "packet") or not original.is_file():
                    raise ValueError(f"Unexpected shared path for {path.stem}: {changed}")
                dest = bundle / changed
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(original, dest)
        subprocess.run(["bash", str(STUDY / "adjudicate.sh"), str(bundles),
                        str(RELEASE / "attestations"), str(args.output)], check=True)


if __name__ == "__main__":
    main()
