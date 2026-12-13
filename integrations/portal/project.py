"""Run a trusted verifier and project its decisions into runner records."""

import hashlib
import json
import subprocess
import sys


def display_fields(clause, row):
    """Only the public counts in this example are approved for publication."""
    status = row["status"]
    fields = {
        "projection": "seikika/assessment/v1", "name": row["name"],
        "obligation": clause["must"], "rationale": clause["why"],
        "contract": clause["evidence"], "selection": row.get("scope", ""),
        "guidance": {
            "pass": "Keep this evidence with the reviewed revision. Measure again when it changes.",
            "fail": clause["fix"],
            "unknown": "Collect a signed measurement for this revision and selection, then verify again.",
            "not_applicable": "No action required. Review the exemption when the clause changes.",
        }[status],
    }
    for source, dest in (("expected_sha256", "revision"), ("required_key", "signer"),
                         ("owner", "exemptionOwner"), ("receipt_sha256", "receiptDigest")):
        if source in row:
            fields[dest] = row[source]
    if status in ("pass", "fail") and clause["evidence"] == "https://example.org/evidence/test-counts/v2":
        facts = row["facts"]
        if status == "fail" and facts.get("failed") == 0:
            fields["guidance"] = "Check test discovery and selection, then rerun the suite."
        fields["observed"] = [f"{facts[k]:,} {k.replace('expected_failed', 'expected failures')}" for k in (
            "passed", "failed", "skipped", "deselected", "expected_failed"
        ) if k in facts]
    return fields


def project(policy, roster, edition, roster_sha256):
    run = subprocess.run(
        ["seikika-verify", "assess", policy, roster, "--edition", edition,
         "--roster-sha256", roster_sha256, "--json"],
        text=True, stdout=subprocess.PIPE, timeout=60,
    )
    if run.returncode not in (0, 1, 2):
        raise ValueError("verification aborted")
    report = json.loads(run.stdout)
    if report["format"] != "seikika/assessment/v1" or report["profile"] != "0.3.0-draft.1":
        raise ValueError("unsupported assessment format or clause profile")
    clause = report["clause"]
    if (report["status"] != ("pass", "fail", "unknown")[run.returncode]
            or clause["sha256"] != edition or not report["rows"]):
        raise ValueError("unexpected verifier response")

    records = {}
    for row in report["rows"]:
        subject, status = row["name"], row["status"]
        identity = json.dumps([clause["id"], subject]).encode()
        key = hashlib.sha256(identity).hexdigest()
        if key in records or status not in ("pass", "fail", "unknown", "not_applicable"):
            raise ValueError("invalid decision")
        fields = {
            "subject": subject, "decision": status, "basis": row["basis"],
            "rosterDigest": roster_sha256,
            "profile": report["profile"], "verifier": report["verifier"],
            "applies": status != "not_applicable",
            "clauseId": clause["id"], "edition": edition, **display_fields(clause, row),
            "reasons": (["Evidence unavailable"] if row["basis"] == "unavailable"
                        else row["reasons"]),
        }
        if status in ("pass", "fail"):
            fields["met"] = status == "pass"
        records[key] = {"type": "record", "kind": "decision", "externalId": "decision:" + key,
                        "data": {"id": key, "verification": fields}}
    return "".join(json.dumps(record) + "\n" for record in records.values())


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit("usage: project.py POLICY ROSTER EDITION_SHA256 ROSTER_SHA256")
    sys.stdout.write(project(*sys.argv[1:]))
