"""Apply this checkout's choices to ordinary CLI receipts. Never infer review outcomes."""

from collections import Counter
import csv
import json
import os
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile

from observe import CLI, TARGET, commands, crates, governance, run

SCORES = (
    "Binary-Artifacts Dangerous-Workflow Dependency-Update-Tool Fuzzing License "
    "Packaging Pinned-Dependencies SAST Security-Policy Token-Permissions"
).split()


def subjects(group):
    if group in {
        "rust-unit-counts",
        "rust-source",
        "rust-coverage",
        "crate-review",
        "test-counts",
        "clippy-run",
    }:
        return sorted(crates())
    if group == "command":
        return commands()
    if group == "decision-command":
        return ["run", "verify", "assess"]
    if group == "openssf":
        return SCORES
    return ["seikika"]


def collect(directory, group, name, identity):
    receipt = directory / f"{group}-{name}.json"
    script = (
        ["examples/rust_counts.py", name]
        if group == "test-counts"
        else ["tools/observe.py", group, name]
    )
    p = subprocess.run(
        [
            CLI,
            "measure",
            ".",
            *identity,
            "--save",
            receipt,
            "--",
            sys.executable,
            "-B",
            *script,
        ],
        text=True,
        capture_output=True,
    )
    if p.stderr and (
        p.returncode
        or group
        in {"clippy-run", "openssf", "clause-authoring", "python-lint", "repository"}
    ):
        print(p.stderr, file=sys.stderr)
    if p.returncode:
        return None, p.stderr[-500:] or f"measurement exited {p.returncode}"
    return receipt, None


def assess(directory, entry, name, cache):
    slug, mode, uri = entry
    group = uri.split("/")[-2]
    if slug == "behavior":
        # The Rust integration test verifies every subject with the pinned clause.
        results = governance()
        if set(results) != {p.stem for p in Path("standards").glob("*.yaml")}:
            raise ValueError("incomplete behavior results")
        if any(r["status"] != "pass" for r in results.values()):
            raise ValueError("invalid governance results")
        return dict(
            status="pass",
            clause_sha256=sha256(
                Path("standards/behavior.yaml").read_bytes()
            ).hexdigest(),
            name="standards",
            basis="governance.rs",
            subjects=results,
            reasons=[],
        )
    key = (group, name)
    identity = ["--name", name, "--scope", f"internal/{group}"]
    if mode == "review":
        reviewer = os.environ.get("REVIEW_KEY")
        source = os.environ.get("REVIEW_DIR")
        if not (reviewer and source):
            return dict(
                name=name,
                status="unknown",
                basis="unavailable",
                reasons=["Independent review or event evidence required"],
            )
        receipt = Path(source) / f"{group}-{name}.json"
        identity.extend(["--key", reviewer])
        error = None
    else:
        if key not in cache:
            cache[key] = collect(directory, group, name, identity)
        receipt, error = cache[key]
    if error:
        return dict(name=name, status="unknown", basis="unavailable", reasons=[error])
    p = run(
        CLI,
        "verify",
        f"standards/{slug}.yaml",
        ".",
        receipt,
        *identity,
        "--json",
        allowed=(0, 1, 2),
    )
    report = json.loads(p.stdout)
    return dict(report["rows"][0], clause_sha256=report["clause"]["sha256"])


def check(directory, full):
    rows = []
    cache = {}
    with Path("standards/inventory.tsv").open() as stream:
        entries = list(csv.reader(stream, delimiter="\t"))[1:]
    if not entries or not {"tests", "behavior"} <= {
        k for k, m, _ in entries if m == "gate"
    }:
        raise ValueError("missing governance gates")
    for entry in entries:
        slug, mode, uri = entry
        if mode != "gate" and not full:
            continue
        for name in subjects(uri.split("/")[-2]):
            try:
                row = assess(directory, entry, name, cache)
            except (RuntimeError, ValueError, OSError, StopIteration) as err:
                row = dict(
                    name=name, status="unknown", basis="unavailable", reasons=[str(err)]
                )
            row.setdefault(
                "clause_sha256",
                sha256(Path(f"standards/{slug}.yaml").read_bytes()).hexdigest(),
            )
            rows.append(dict(row, clause=slug, mode=mode, evidence=uri))
            if row["status"] != "pass":
                print(mode, slug, name, row["status"], *row["reasons"])
    digests = {r["expected_sha256"] for r in rows if r.get("expected_sha256")}
    if len(digests) != 1:
        raise ValueError("no consistent repository snapshot")
    return rows


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["--all"]):
        raise SystemExit("usage: check.py [--all]")
    full = bool(sys.argv[1:])
    output = TARGET / ("standards.json" if full else "gates.json")
    if output.resolve().is_relative_to(Path.cwd()):
        raise SystemExit("use an external build directory")
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        root = Path(tmp)
        rows = check(root, full)
        receipts = {p.stem: p.read_text() for p in root.glob("*.json")}
        report = root / "summary"
        report.write_text(
            json.dumps(dict(rows=rows, receipts=receipts), indent=2) + "\n"
        )
        report.replace(output)
    for mode in ("gate", "report", "review"):
        selected = [r for r in rows if r["mode"] == mode]
        if selected:
            print(
                mode,
                len({r["clause"] for r in selected}),
                "clauses, subject decisions",
                dict(Counter(r["status"] for r in selected)),
            )
    print("Local gates determine exit status.", output)
    sys.exit(any(r["status"] != "pass" and r["mode"] == "gate" for r in rows))
