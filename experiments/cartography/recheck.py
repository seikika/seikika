"""Check pinned receipts offline or replay the registered tasks in an isolated copy."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
STUDIES = {
    "run": ("results", 18),
    "workloads": ("cluster", 12),
    "storage": ("storage", 24),
    "scale": ("scale-results", 10),
}
ENGINE = Path("target/release/examples/inventory")


def sources():
    paths = [HERE / f"{name}.py" for name in (*STUDIES, "fixtures")]
    paths.extend(
        [
            HERE / "proposals.json",
            ROOT / "Cargo.lock",
            ROOT / "rust-toolchain.toml",
            ROOT / "crates/seikika-model/schema/manifest.schema.json",
            ROOT / "extensions/connectors/python/seikika_connector.py",
            ROOT / "crates/seikika-derive/examples/inventory.rs",
        ]
    )
    # Preserve all inputs of the original comparison as new providers are added.
    for package in ("inventory", "aws", "azure", "gcp", "kubernetes"):
        folder = ROOT / "integrations/cloud/packages" / ("cloud-" + package)
        for pattern in ("*.yaml", "*.py"):
            paths.extend(folder.rglob(pattern))
    for crate in ("model", "expr", "derive"):
        paths.extend((ROOT / f"crates/seikika-{crate}/src").rglob("*.rs"))
    return {
        str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(paths)
    }


def validate(receipt):
    if receipt["sources"] != sources():
        raise ValueError("replay sources changed since the saved run")
    for study, (name, count) in STUDIES.items():
        actual = receipt["runs"][study]
        original = json.loads((HERE / f"{name}.json").read_bytes())
        if actual["cartography"] != "0.145.0" or actual["neo4j"] != "5.26.0":
            raise ValueError(f"{study}: wrong versions")
        if len(actual["trials"]) != count:
            raise ValueError(f"{study}: wrong trial count")
        fields = (
            ["tick", "namespaces", "paths", "entities", "walks", "reused"]
            if study == "scale"
            else ["provider", "trial", "size", "namespaces", "rows", "arm"]
        )
        for prior, row in zip(original["trials"], actual["trials"], strict=True):
            if row["exact"] is not True or any(
                row.get(k) != prior.get(k) for k in fields
            ):
                raise ValueError(f"{study}: incomplete or mismatched trial")
            for key in (
                ["expected", "rustDigest", "cartographyDigest"]
                if study == "scale"
                else ["expected", "actual"]
            ):
                if row[key] != prior["expected"]:
                    raise ValueError(f"{study}: changed result for {key}")


def collect(folder):
    runs = {
        study: json.loads((folder / f"{name}.json").read_bytes())
        for study, (name, _) in STUDIES.items()
    }
    result = {"sources": sources(), "runs": runs}
    validate(result)
    return result


def replay():
    with tempfile.TemporaryDirectory() as tmp:
        clone = Path(tmp)
        folder = clone / "experiments/cartography"
        before = sources()
        for relative in before:
            dest = clone / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / relative, dest)
        (clone / ENGINE).parent.mkdir(parents=True)
        (clone / ENGINE).symlink_to((ROOT / ENGINE).resolve(strict=True))
        for study in STUDIES:
            subprocess.run(
                [sys.executable, "-B", folder / f"{study}.py"], cwd=clone, check=True
            )
        if sources() != before:
            raise ValueError("source changes during replay")
        return collect(folder)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--replay",
        type=Path,
        metavar="NEW_FILE",
        help="requires exclusive disposable Neo4j on localhost:17687",
    )
    args = parser.parse_args()
    if args.replay:
        if args.replay.exists():
            parser.error("choose a new file")
        receipt = replay()
        with args.replay.open("x") as stream:
            json.dump(receipt, stream, indent=2)
            stream.write("\n")
    else:
        validate(json.loads((HERE / "verification-current.json").read_bytes()))
    print(
        "Verified 27 paired loads and 10 resident snapshots against the registered results."
    )
