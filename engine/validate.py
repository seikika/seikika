"""Evaluate package clauses on an independently enrolled subject and JSON receipts."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import operator
from pathlib import Path
import sys

sys.dont_write_bytecode = True

from integrity import load_verified_bundle  # noqa: E402
from records import DataError, field_type, nonempty, read_json, object_digest  # noqa: E402


STATUS = ("pass", "fail", "unknown", "skipped", "blocked")
OPS = {"eq": operator.eq, "gt": operator.gt, "gte": operator.ge, "lt": operator.lt, "lte": operator.le}
IDENTITY = ("kind", "id", "revision")


def subject_from(data):
    if not isinstance(data, dict) or not all(nonempty(data.get(k)) for k in (*IDENTITY, "phase")):
        raise DataError("subject needs nonempty kind, id, revision and phase")
    if set(data) - {*IDENTITY, "phase", "labels"}:
        raise DataError("subject has unexpected fields")
    labels = data.get("labels", {})
    if not isinstance(labels, dict) or not all(nonempty(k) and isinstance(v, str) for k, v in labels.items()):
        raise DataError("subject.labels must contain string labels")
    return {**data, "labels": labels}


def scope(applies, subject):
    if applies["kind"] != subject["kind"]:
        return "skipped", ["subject kind outside clause scope"]
    if subject["phase"] not in applies["phases"]:
        return "skipped", ["phase outside clause scope"]
    missing = []
    for name, expected in applies["labels"].items():
        if name not in subject["labels"]:
            missing.append(name)
        elif subject["labels"][name] != expected:
            return "skipped", [f"explicit label {name!r} outside clause scope"]
    return ("unknown", [f"missing enrollment label {name!r}" for name in missing]) if missing else (None, [])


def possible(receipt, ref, subject):
    """Unbound malformed rows may be relevant. Explicit foreign identities cannot match."""
    if not isinstance(receipt, dict):
        return True
    expected = {"contract": ref, "phase": subject["phase"]}
    if any(nonempty(receipt.get(k)) and receipt[k] != v for k, v in expected.items()):
        return False
    who = receipt.get("subject")
    if isinstance(who, dict):
        return not any(nonempty(who.get(k)) and who[k] != subject[k] for k in IDENTITY)
    return True


def check_receipt(r, ref, contract_digest, schema, subject):
    if not isinstance(r, dict) or r.get("contractDigest") != contract_digest:
        return [f"missing or stale contractDigest for {ref}; expected {contract_digest}"]
    if set(r) != {"contract", "contractDigest", "phase", "subject", "values", "producer", "source"}:
        return ["receipt requires contract, contractDigest, phase, subject, values, producer and source"]
    expected = {k: subject[k] for k in IDENTITY}
    if r["contract"] != ref or r["phase"] != subject["phase"] or r["subject"] != expected:
        return ["receipt identity does not match the complete enrolled binding"]
    p = r["producer"]
    if not isinstance(p, dict) or set(p) != {"name", "version"} or not all(nonempty(p[k]) for k in p):
        return ["receipt producer needs a name and version"]
    if not nonempty(r["source"]):
        return ["missing evidence source locator"]
    values, fields = r["values"], schema["fields"]
    if not isinstance(values, dict):
        return ["receipt.values must be an object"]
    diagnostics = []
    for name, field in fields.items():
        if name not in values or not field_type(values[name], field["type"]):
            diagnostics.append(f"field {name!r} requires {field['type']} ({field['unit']})")
    diagnostics.extend(f"undeclared receipt field {name!r}" for name in values.keys() - fields.keys())
    return diagnostics


def measured(clause, schema, contract_digest, subject, receipts):
    ref = clause["contract"]
    candidates = [r for r in receipts if possible(r, ref, subject)]
    if not candidates:
        return "unknown", [f"no receipt matching {ref}, subject, revision and phase"], None
    if len(candidates) != 1:
        return "unknown", [f"{len(candidates)} potentially matching receipts for {ref}; expected exactly one"], None
    r = candidates[0]
    diagnostics = check_receipt(r, ref, contract_digest, schema, subject)
    if diagnostics:
        return "unknown", diagnostics, None
    status = "pass"
    for term in clause["check"]["all"]:
        field, op, want = term["field"], term["op"], term["value"]
        got = r["values"][field]
        ok = OPS[op](got, want)
        status = status if ok else "fail"
        diagnostics.append(f"{field}={json.dumps(got)} {schema['fields'][field]['unit']}; "
                           f"expected {op} {json.dumps(want)} ({'pass' if ok else 'fail'})")
    evidence = {k: r[k] for k in ("source", "producer", "contract", "contractDigest", "values")}
    return status, diagnostics, evidence


def assess(bundle, data, receipts):
    subject = subject_from(data)
    if not isinstance(receipts, list):
        raise DataError("expected receipts to be an array")
    results = {}
    for key in bundle["order"]:
        c = bundle["clauses"][key]
        scoped, diagnostics = scope(c["applies"], subject)
        evidence = None
        blockers = []
        if scoped:
            observed = status = scoped
        else:
            observed, diagnostics, evidence = measured(
                c, bundle["contracts"][c["contract"]], bundle["contractDigests"][c["contract"]], subject, receipts)
            blockers = [k for k in c["requires"] if results[k]["status"] != "pass"]
            status = "blocked" if blockers else observed
        origin = bundle["origins"][key]
        binding = {"id": key, "definitionDigest": origin["definitionDigest"],
                   "subject": {k: subject[k] for k in (*IDENTITY, "phase")}, "labels": subject["labels"]}
        digest = sha256(json.dumps(binding, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        receipt_digest = None
        closure_evidence_digest = None
        if evidence is not None:
            receipt_digest = object_digest({**evidence, "phase": subject["phase"],
                                           "subject": {k: subject[k] for k in IDENTITY}})
            deps = {dep: results[dep]["evidenceDigest"] for dep in c["requires"]}
            if all(value is not None for value in deps.values()):
                closure_evidence_digest = object_digest({"id": key, "receiptDigest": receipt_digest, "requires": deps})
        results[key] = {"id": key, "status": status, "observed": observed, "blockers": blockers,
                        "origin": origin, "diagnostics": diagnostics, "evidence": evidence,
                        "bindingDigest": "sha256:"+digest, "policyClosureDigest": origin["policyClosureDigest"],
                        "receiptDigest": receipt_digest, "evidenceDigest": closure_evidence_digest}
    counts = Counter(x["status"] for x in results.values())
    overall = next((s for s in ("fail", "blocked", "unknown", "pass") if counts[s]), "skipped")
    applicable_evidence = {k: r["evidenceDigest"] for k, r in results.items() if r["status"] != "skipped"}
    complete = applicable_evidence and all(v is not None for v in applicable_evidence.values())
    return {"subject": subject, "status": overall, "policyDigest": bundle["policyDigest"],
            "evidenceDigest": object_digest(applicable_evidence) if complete else None, "counts": {s: counts[s] for s in STATUS},
            "clauses": [results[key] for key in sorted(results)]}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--subject", type=Path, required=True)
    cli.add_argument("--receipts", type=Path, required=True)
    cli.add_argument("--expect-bundle-digest", help="Verify a digest obtained independently from the publisher.")
    args = cli.parse_args()
    try:
        bundle = load_verified_bundle(Path(__file__).parent, args.expect_bundle_digest)
        result = assess(bundle, read_json(args.subject), read_json(args.receipts))
    except (OSError, ValueError) as exc:
        print(json.dumps({"error": str(exc)}))
        return 3
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    return {"pass": 0, "fail": 1}.get(result["status"], 2)


if __name__ == "__main__":
    sys.exit(main())
