"""Consumer-side self-application trial, using the ordinary CLI and reviewed local code."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import runpy
import yaml

# Consumer choice. Never compute the acceptance pin from the candidate at run time.
APPROVED = (Path(__file__).resolve().parents[1] / "standards/behavior.sha256").read_text().strip()
spec, cli = (Path(arg).resolve() for arg in sys.argv[1:3])
examples = spec / "examples"
policy = examples / "behavior.yaml"
if sha256(policy.read_bytes()).hexdigest() != APPROVED:
    raise SystemExit("Unreviewed behavior policy. Compare against the approved edition before updating the pin.")


def invoke(*args, expected=0):
    p = subprocess.run([cli, *args], text=True, stdout=subprocess.PIPE)
    if p.returncode != expected:
        raise AssertionError((args, p.returncode, p.stdout))
    return p.stdout.strip()


def scope():
    return "examples:" + sha256(probe.read_bytes()).hexdigest() + ":" + sha256(cases.read_bytes()).hexdigest()


def observe(path, receipt):
    selection = scope()
    invoke("measure", path, "--name", path.stem, "--save", receipt, "--sign", key,
           "--scope", selection, "--", sys.executable, "-B", probe, path)
    if selection != scope():
        raise AssertionError("measurement inputs changed")
    return dict(path=str(path), key=public, receipt=str(receipt), scope=selection)


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    key = root / "issuer.pk8"
    public = invoke("keygen", key)
    probe, cases = root / "reference.py", root / "vectors.json"
    probe.write_bytes((spec / probe.name).read_bytes())
    cases.write_bytes((spec / cases.name).read_bytes())
    subjects = sorted(examples.glob("*.yaml"))
    # Parse every clause and reject duplicate IDs before measuring behavior.
    invoke("pack", *subjects, "--out", root / "clauses.json")
    roster = {p.stem: observe(p, root / (p.stem + ".json")) for p in subjects}
    inventory = root / "inventory.json"
    inventory.write_text(json.dumps(roster))
    if any(entry["scope"] != scope() for entry in roster.values()):
        raise AssertionError("inconsistent reference or example set")
    result = json.loads(invoke("assess", policy, inventory, "--json"))
    rows = {r["name"]: r for r in result["rows"]}
    if (set(rows) != set(roster) or any(r["status"] != "pass" for r in rows.values())
            or result["clause"]["sha256"] != APPROVED or rows["behavior"]["expected_sha256"] != APPROVED):
        raise AssertionError(result)
    print(f"Verified all {len(rows)} clauses including the policy itself ({APPROVED[:12]})")

    # A laxer candidate and its own weaker examples can be internally consistent.
    candidate = root / "behavior.yaml"
    candidate.write_text(policy.read_text().replace("a pass, an unknown and", "a pass and")
                         .replace("  unknowns: {min: 1}\n", ""))
    vectors = json.loads(cases.read_bytes())
    cases.write_text(json.dumps([v for v in vectors if v[0] != "behavior" or
                                 (v[2] != "unknown" and v[1].get("unknowns") != 0)]))
    receipt = root / "candidate.json"
    observe(candidate, receipt)

    def check(rule, subject, evidence, expected):
        report = json.loads(invoke("verify", rule, subject, evidence, "--name", "behavior",
                                   "--scope", scope(), "--key", public, "--json", expected=expected))
        return report["rows"][0]

    stale = check(policy, policy, root / "behavior.json", 2)
    own = check(candidate, candidate, receipt, 0)
    prior = check(policy, candidate, receipt, 1)
    if (stale["basis"] != "scope_mismatch" or own["receipt_sha256"] != prior["receipt_sha256"]
            or prior["reasons"] != ["unknowns: expected >= 1, observed 0"]):
        raise AssertionError((stale, own, prior))
    print("Changed vectors → unknown. Weakened candidate → self pass, approved policy fail.")
    if len(sys.argv) == 4:
        Path(sys.argv[3]).write_text(json.dumps({
            "assessment": result, "changed_vectors": stale, "weak_self": own,
            "weak_under_approved_policy": prior,
        }, indent=2) + "\n")

# Apply the independent implementation to every internal decision as well.
reference = runpy.run_path(str(spec / "reference.py"))
adopted = Path("standards")
internal = json.loads((adopted / "vectors.json").read_text())
files = sorted(adopted.glob("*.yaml"))
if {p.stem for p in files} != {v[0] for v in internal}:
    raise AssertionError("incomplete internal examples")
approved = yaml.safe_load(policy.read_bytes())["require"]
for path in files:
    facts, missed = reference["examples"](path, internal)
    if reference["decide"](approved, facts) != "pass":
        raise AssertionError((path, facts, missed))
print(f"Independent reference checked {len(internal)} decisions across {len(files)} internal clauses")
