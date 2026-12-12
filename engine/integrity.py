"""Verify a compiled standards directory with the Python standard library."""
from hashlib import sha256
import json
from pathlib import Path
import re

from records import DataError, object_digest, read_json

SEAL = "bundle-integrity.json"
FORMAT = "portable-bundle-integrity/1"
BASE_FILES = {
    "standard.json", "source-map.json", "standard.md", "standard.html", "agent.md", "SKILL.md",
    "records.py", "validate.py", "integrity.py", ".opencodereview/rule.json",
    ".opencodereview/rules/standards.md",
}
PACKAGE_NAME = re.compile(r"[a-z][a-z0-9]*(?:-[a-z0-9]+)*")


def check(ok, message):
    if not ok:
        raise DataError("bundle integrity: " + message)


def artifact_digest(path):
    return "sha256:" + sha256(path.read_bytes()).hexdigest()


def artifact_files(bundle):
    paths = BASE_FILES.copy()
    for name, package in bundle["packages"].items():
        check(isinstance(name, str) and PACKAGE_NAME.fullmatch(name), "invalid package name")
        source = f"sources/{name}/standard.yaml"
        check(package["file"] == source, f"invalid source path for {name}")
        paths.add(source)
    return paths


def seal_bundle(root, bundle):
    """Record a checksum for every compiler-produced file before atomic publication."""
    files = {path: artifact_digest(root / path) for path in sorted(artifact_files(bundle))}
    seal = {"format": FORMAT, "digest": object_digest(files), "files": files}
    (root / SEAL).write_text(json.dumps(seal, indent=2, sort_keys=True) + "\n")


def contents(root, relative):
    path = root / relative
    check(path.is_file() and path.resolve() == root / relative, f"expected a regular bundle file: {relative}")
    return path


def verify_model(bundle, sealed_files):
    check(bundle["apiVersion"] == "portable-bundle/1", "unsupported bundle format")
    clauses, origins, order = bundle["clauses"], bundle["origins"], bundle["order"]
    check(isinstance(order, list) and order and len(order) == len(set(order))
          and set(order) == clauses.keys() == origins.keys(), "incomplete clause index or evaluation order")
    required_contracts = {ref: object_digest({"id": ref, "schema": schema})
                          for ref, schema in bundle["contracts"].items()}
    check(required_contracts == bundle["contractDigests"], "inconsistent contract digest index")
    closures = {}
    for cid in order:
        clause, origin = clauses[cid], origins[cid]
        pkg = cid.split("#", 1)[0]
        package = bundle["packages"][pkg]
        check(clause["id"] == origin["id"] == cid and origin["package"] == pkg, f"identity mismatch for {cid}")
        check(origin["version"] == package["version"] and origin["file"] == package["file"]
              and origin["packageDigest"] == package["digest"] == sealed_files[package["file"]],
              f"source provenance mismatch for {cid}")
        ref = clause["contract"]
        check(ref == origin["contract"] == pkg + "#" + clause["check"]["contract"]
              and required_contracts[ref] == origin["contractDigest"], f"contract mismatch for {cid}")
        definition = object_digest({"clause": clause, "contract": bundle["contracts"][ref]})
        check(definition == origin["definitionDigest"], f"definition digest mismatch for {cid}")
        prerequisites = clause["requires"]
        check(all(dep in closures and clauses[dep]["applies"]["kind"] == clause["applies"]["kind"]
                  for dep in prerequisites), f"invalid prerequisite order or scope for {cid}")
        check(all(target in clauses for target in clause["seeAlso"]), f"unresolved reference in {cid}")
        closures[cid] = object_digest({"id": cid, "definitionDigest": definition,
                                       "requires": {dep: closures[dep] for dep in prerequisites}})
        check(closures[cid] == origin["policyClosureDigest"], f"closure digest mismatch for {cid}")
    check(object_digest(closures) == bundle["policyDigest"], "policy digest mismatch")


def load_verified_bundle(directory: Path, expected_digest=None):
    """Load a sealed compiler output; allow unrelated user files alongside it."""
    root = directory.resolve(strict=True)
    try:
        seal = read_json(contents(root, SEAL))
        check(seal["format"] == FORMAT and isinstance(seal["files"], dict), "invalid file index")
        files = seal["files"]
        digest = object_digest(files)
        check(digest == seal["digest"], "file index digest mismatch")
        check(expected_digest is None or expected_digest == digest, "bundle differs from external expected digest")
        bundle_path = contents(root, "standard.json")
        check(artifact_digest(bundle_path) == files.get("standard.json"), "modified standard.json")
        bundle = read_json(bundle_path)
        check(files.keys() == artifact_files(bundle), "incomplete or unexpected release file index")
        for name in files:
            check(artifact_digest(contents(root, name)) == files[name], f"modified {name}")
        check(read_json(root / "source-map.json") == bundle["origins"], "independent source map differs")
        verify_model(bundle, files)
        return bundle
    except (KeyError, TypeError, AttributeError, IndexError) as exc:
        raise DataError(f"bundle integrity: malformed release structure ({exc})") from exc
