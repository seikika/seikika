"""Replay the same raw cases as the portable readers through the offline CLI."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "assurance"))
from check import PROFILE, internal_cases, require_cases

EXIT = {"pass": 0, "fail": 1, "unknown": 2, "invalid-clause": 3}


def validate(case, run):
    status = case["expected"]
    if run.returncode != EXIT[status]:
        raise AssertionError((case["name"], "exit", EXIT[status], run.returncode, run.stderr))
    if status == "invalid-clause":
        if run.stdout.strip() or not run.stderr.startswith("error:"):
            raise AssertionError((case["name"], "expected a CLI input error", run))
        return
    result = json.loads(run.stdout)
    row, = result["rows"]
    basis = case.get("expected_basis", "missing_facts" if status == "unknown" else "evaluated")
    actual = (result["profile"], result["status"], row["status"], row["basis"])
    if actual != (PROFILE, status, status, basis):
        raise AssertionError((case["name"], status, basis, actual))
    if basis not in ("evaluated", "missing_facts") and "facts" in row:
        raise AssertionError((case["name"], "rejected observation disclosed facts"))


def examples(root):
    contracts = {"tests": "test-counts/v1", "backups": "restore-drill/v1",
                 "behavior": "clause-examples/v1", "suite": "test-counts/v2", "selection": "test-counts/v2"}
    if {p.stem for p in (root / "examples").glob("*.yaml")} != set(contracts):
        raise AssertionError("review added or removed clauses against the consumer inventory")
    known = {}
    for name, contract in contracts.items():
        path = root / f"examples/{name}.yaml"
        if name != "backups":
            folder = "trial" if name in {"suite", "selection"} else "standards"
            if path.read_bytes() != Path(folder, name + ".yaml").read_bytes():
                raise AssertionError(f"shared {name} edition diverged")
        known[path.read_text()] = f"https://example.org/evidence/{contract}"
    return known


def exercise(binary, directory, cases, evidence_by_clause):
    rule, subject, receipt, absent = (directory / name for name in ("rule.yaml", "input", "receipt", "absent"))
    subject.write_bytes(b"input")
    digest = hashlib.sha256(subject.read_bytes()).hexdigest()

    def verify(path):
        return subprocess.run([binary, "verify", rule, subject, path, "--json"],
                              text=True, capture_output=True)

    for case in cases:
        clause = case["clause"]
        rule.write_bytes(clause.encode())
        if case["facts"] is None:
            run = verify(absent)
        else:
            # Ask Rust for metadata once per distinct valid clause. Preserve
            # explicit mismatches and test invalid clauses with a real receipt.
            evidence = case.get("evidence") or evidence_by_clause.get(clause)
            if evidence is None:
                if case["expected"] == "invalid-clause":
                    evidence = "https://example.org/unused"
                else:
                    probe = verify(absent)
                    validate(dict(name=case["name"], expected="unknown", expected_basis="unavailable"), probe)
                    evidence = json.loads(probe.stdout)["clause"]["evidence"]
                    evidence_by_clause[clause] = evidence
            statement = json.dumps({
                "_type": "https://in-toto.io/Statement/v1",
                "subject": [{"name": "." if case.get("subject_matches", True) else "other",
                             "digest": {"sha256": digest}}],
                "predicateType": evidence,
            })
            # Parsing here would erase duplicate keys and change numeric tokens.
            receipt.write_bytes((statement[:-1] + ',"predicate":' + case["facts"] + '}').encode())
            run = verify(receipt)
        validate(case, run)
        yield case


def main(root, binary):
    if (root / "VERSION").read_text().strip() != PROFILE:
        raise ValueError("review the new draft profile")
    public = json.loads(subprocess.check_output([sys.executable, "-B", root / "compare.py", "--export"]))
    known = examples(root)
    with tempfile.TemporaryDirectory() as tmp:
        for name, cases in (("public", public), ("internal", internal_cases())):
            require_cases(name, cases)
            checked = list(exercise(binary, Path(tmp), cases, known))
            require_cases(name, checked)
            print(f"Rust CLI matched {len(checked)} {name} cases")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(),
         Path(sys.argv[2] if len(sys.argv) > 2 else "target/debug/seikika-verify").resolve())
