"""Run the local PostgreSQL review, retain measurements and verify both scorecards."""

import argparse
from contextlib import contextmanager
import fcntl
import hashlib
from datetime import date
import json
from pathlib import Path
import subprocess
import tempfile

import yaml

from collect import TOPICS, git, history, revision
from database import CANDIDATE, PROFILE, ROOT, Mismatch, availability, cluster, convergence, database, expect, require, run, sql
from handoff import handoff, recovery
from workload import compare


def digest(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def check_contracts(folder, release):
    files = git("ls-files", "*schema-contract.yaml").splitlines()
    require(len(files) == 2, "review the PostgreSQL schema inventory")
    base = git("merge-base", release, "HEAD")
    checks = []
    for ref in sorted({base, release}):
        original = git("ls-tree", "-r", "--name-only", ref).splitlines()
        require({p for p in original if p.endswith("schema-contract.yaml")} == set(files),
                "contract inventory changed, reconcile paths")
        for path in files:
            checks.append(run(CANDIDATE / "seikika", "contract", "check", path, "--against", ref))
            old = yaml.safe_load(git("show", f"{ref}:{path}"))
            new = yaml.safe_load((ROOT / path).read_bytes())
            expect(new["migrations"][:len(old["migrations"])] == old["migrations"],
                    f"released migration prefix changed in {path}")
    (folder / "contracts.txt").write_text("".join(checks))
    scripts = [str(path.relative_to(ROOT)) for file in files for path in sorted(((ROOT / file).parent / "migrations").glob("*.sql"))]
    require(run("squawk", "--version").strip() == "squawk " + PROFILE["squawk"], "Squawk version drift")
    lint = subprocess.run(["squawk", "--pg-version", "16.0", "--assume-in-transaction",
                           "--reporter", "json", *scripts], cwd=ROOT, text=True, capture_output=True, timeout=60)
    require(lint.returncode in (0, 1), lint.stderr)
    findings = json.loads(lint.stdout)
    save(folder / "squawk.json", findings)
    released = set(git("ls-tree", "-r", "--name-only", release).splitlines())
    new = [f for f in findings if f["file"] not in released]
    print(f"Squawk: {len(findings)} historical and new warnings, {len(new)} on new files", flush=True)
    require(not new, "inspect new migration warnings in squawk.json")
    require(not lint.returncode or findings, "Squawk failed without findings")


@contextmanager
def observing(results, topic, field):
    try:
        yield
    except Mismatch as exc:
        results["facts"][topic] = {field: False}
        results["violation"] = str(exc)
        raise


def run_checks(env, old, folder, results):
    builds = dict(baseline=old, candidate=CANDIDATE)
    results["postgres"] = run("postgres", "--version").strip()
    results["clients"] = {name: {cli: digest(build / cli) for cli in ("seikika", "seikika-dx")}
                          for name, build in builds.items()}
    results["fixture"] = digest(ROOT / "examples/reference-portal/fixtures/idp.ndjson")
    save(folder / "selection.json", results)
    with observing(results, "history", "history_intact"):
        check_contracts(folder, PROFILE["release"])
    fresh = database(env, "fresh")
    sql(fresh, "CREATE SCHEMA custom")
    with observing(results, "history", "schema_matches"):
        convergence(fresh)
    db = database(env, "upgrade")
    sql(db, "CREATE SCHEMA custom")
    facts = results["facts"]
    print("Checking release → mixed → rollback → candidate", flush=True)
    with observing(results, "upgrade", "round_trip"):
        token, report = handoff(db, old, results["handoffs"])
    facts["history"] = dict(history_intact=True, schema_matches=True)
    # The handoff has no repair or manual SQL step. A failed switch aborts the run.
    facts["upgrade"] = dict(round_trip=True, manual_steps=0)
    print("Restoring and verifying the application checkpoint", flush=True)
    with observing(results, "recovery", "state_verified"):
        facts["recovery"] = recovery(env, db, token, report, results["recovery"])
    print("Checking blocked, interrupted and concurrent startup", flush=True)
    facts["availability"] = availability(env, folder, results["availability"])
    print("Measuring paired client windows and plans", flush=True)
    facts["workload"] = compare(env, builds, folder, results["workload"])


def record(folder, source, facts):
    ledger = history()
    rows = json.loads(ledger.read_bytes()) if ledger.exists() else []
    subject = folder / "revision"
    subject.write_text(source + "\n")
    for topic in TOPICS:
        if topic not in facts:
            continue
        slug = "postgres-" + topic
        clause = ROOT / f"standards/{slug}.yaml"
        profile = ROOT / f"standards/{slug}.contract.yaml"
        receipt = folder / f"{slug}.json"
        measurement = folder / f"{topic}-facts.json"
        save(measurement, dict(predicateType=yaml.safe_load(profile.read_bytes())["id"], predicate=facts[topic]))
        run("seikika-verify", "measure", subject, "--profile", profile, "--save", receipt,
            "--", "cat", measurement)
        rows.append(dict(slug=slug, date=date.today().isoformat(), edition=digest(clause),
                         subject=str(subject.relative_to(ledger.parent)),
                         receipt=str(receipt.relative_to(ledger.parent))))
    pending = folder / "ledger.json"
    save(pending, rows)
    pending.replace(ledger)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=Path, help="trusted release binaries and revision file")
    old = parser.parse_args().baseline.resolve()
    source = revision()
    require(source, "stage the candidate and remove unrelated untracked inputs before measuring")
    require((old / "revision").read_text().strip() == PROFILE["release"], "wrong baseline revision")
    require(old != CANDIDATE.resolve(), "the release and candidate must be separate builds")
    parent = history().parent
    parent.mkdir(parents=True, exist_ok=True)
    with (parent / "review.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        rehearse(parent, old, source)


def rehearse(parent, old, source):
    folder = Path(tempfile.mkdtemp(dir=parent))
    pending = parent / (source + ".pending")
    pending.write_text(folder.name)
    run("cargo", "build", "--locked", "-p", "seikika-cli", "-p", "seikika-dx", timeout=1800)
    print(f"Local evidence {folder}", flush=True)
    results = dict(profile=PROFILE, revision=source, facts={}, handoffs=[], recovery={}, availability={}, workload={})
    try:
        with cluster() as env:
            run_checks(env, old, folder, results)
        require(revision() == source, "checkout changed during rehearsal")
    except Mismatch:
        if revision() == source:
            record(folder, source, results["facts"])
        raise
    finally:
        save(folder / "measurements.json", results)
    record(folder, source, results["facts"])
    pending.unlink()
    report = json.loads(run("seikika", "report", ".seikika/postgres", "-o", "json"))
    save(folder / "report.json", report)
    require(not report["fixtures"], "a live report is required")
    expected = {"postgres-change": {"history", "upgrade", "availability"},
                "postgres-operations": {"workload", "recovery"}}
    for card, rules in expected.items():
        row = report["scores"][card]["pg:" + source]
        print(card, row)
        require(row["level"] == "gold" and row["rules"] == dict.fromkeys(rules, "pass"), "review incomplete")


if __name__ == "__main__":
    main()
