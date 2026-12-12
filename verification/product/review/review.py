"""Bind independent review notes to a product artifact with seikika-verify."""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile

CLAUSE = Path(__file__).with_name("agreement.yaml")
CLI = os.environ.get("VERIFY", "seikika-verify")
CONTRACT = "https://seikika.com/evidence/product-review/v1"
VERDICTS = {"accept": {"accepted": True}, "object": {"accepted": False}, "unsure": {}}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unique(pairs):
    data = dict(pairs)
    if len(data) != len(pairs):
        raise ValueError("duplicate entry")
    return data


def fields(data, names):
    if not isinstance(data, dict) or set(data) != set(names.split()):
        raise ValueError("expected fields " + names)
    if any(not isinstance(v, str) or not v.strip() for v in data.values()):
        raise ValueError("nonblank text required")


def validate(plan):
    if not isinstance(plan, dict):
        raise ValueError("invalid request")
    fields({k: v for k, v in plan.items() if k != "reviewers"},
           "artifact edition decision context challenge expires")
    roster = plan.get("reviewers")
    if not isinstance(roster, dict) or len(roster) < 2:
        raise ValueError("assign at least two independent reviewers")
    for role, entry in roster.items():
        if not re.fullmatch("[a-z][a-z0-9-]{0,47}", role):
            raise ValueError("invalid review role")
        fields(entry, "reviewer key")
        if not re.fullmatch("[0-9a-f]{64}", entry["key"]):
            raise ValueError("invalid public key")
    for key in ("reviewer", "key"):
        if len({r[key].strip().casefold() for r in roster.values()}) != len(roster):
            raise ValueError("distinct reviewer identities and public keys required")
    if dt.date.fromisoformat(plan["expires"]) <= dt.datetime.now(dt.timezone.utc).date():
        raise ValueError("review request expired, obtain a new decision")


def check_note(raw):
    note = json.loads(raw, object_pairs_hook=unique)
    fields(note, "decision evidence rationale next")
    if note["decision"] not in VERDICTS:
        raise ValueError("expected accept, object or unsure")
    return VERDICTS[note["decision"]]


def issue(args):
    plan = dict(artifact=digest(args.artifact.read_bytes()), decision=args.decision,
                edition=digest(CLAUSE.read_bytes()), context=args.context,
                challenge=secrets.token_hex(24), expires=args.expires,
                reviewers=json.loads(args.roster.read_bytes(), object_pairs_hook=unique))
    validate(plan)
    raw = (json.dumps(plan, indent=2) + "\n").encode()
    with args.request.open("xb") as stream:
        stream.write(raw)
    print(digest(raw))


def sign(args, plan, approved):
    if args.role not in plan["reviewers"]:
        raise ValueError("unassigned role")
    note = args.folder / (args.role + ".json")
    raw = note.read_bytes()
    check_note(raw)
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        request = tmp / "request"
        request.write_bytes(approved)
        copy = tmp / "note"
        copy.write_bytes(raw)
        artifact = tmp / "artifact"
        artifact.write_bytes(args.artifact.read_bytes())
        if digest(artifact.read_bytes()) != plan["artifact"]:
            raise ValueError("artifact changed")
        receipt = tmp / "signed"
        context = ["--name", args.role, "--scope", digest(raw),
                   "--challenge", plan["challenge"], "--profile", request]
        subprocess.run([CLI, "measure", artifact, *context, "--sign", args.key,
                        "--save", receipt, "--", sys.executable, "-B", __file__, "facts", copy], check=True)
        result = subprocess.run([CLI, "verify", CLAUSE, artifact, receipt, *context,
                                 "--key", plan["reviewers"][args.role]["key"], "--json"],
                                capture_output=True, text=True)
        if result.returncode not in (0, 1, 2) or json.loads(result.stdout)["rows"][0]["facts"] != check_note(raw):
            raise ValueError("wrong signer or invalid receipt")
        with (args.folder / (args.role + ".dsse")).open("xb") as stream:
            stream.write(receipt.read_bytes())


def assess(args, plan):
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        roster, notes = {}, {}
        for role, reviewer in plan["reviewers"].items():
            receipt = tmp / (role + ".dsse")
            row = dict(sha256=plan["artifact"], receipt=receipt.name, key=reviewer["key"],
                       challenge=plan["challenge"], profile_sha256=args.pin)
            roster[role] = row
            try:
                raw = (args.folder / (role + ".json")).read_bytes()
                notes[role] = check_note(raw)
                row["scope"] = digest(raw)
                receipt.write_bytes((args.folder / receipt.name).read_bytes())
            except (ValueError, OSError, RecursionError):
                # Keep every expected reviewer in the roster even without a usable note.
                continue
        inventory = tmp / "roster.json"
        inventory.write_text(json.dumps(roster))
        command = [CLI, "assess", CLAUSE, inventory, "--edition", plan["edition"],
                   "--roster-sha256", digest(inventory.read_bytes()), "--json"]
        result = subprocess.run(command, text=True, stdout=subprocess.PIPE)
        if result.returncode not in (0, 1, 2):
            raise ValueError("verification unavailable")
        report = json.loads(result.stdout)
        for row in report["rows"]:
            name = row["name"]
            row["reviewer"] = plan["reviewers"][name]["reviewer"]
            if "facts" in row and json.dumps(row["facts"], sort_keys=True) != json.dumps(notes.get(name), sort_keys=True):
                raise ValueError(f"{name} signed facts disagree with the review note")
        report["request"] = args.pin
        print(json.dumps(report, indent=2))
        return result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    verbs = parser.add_subparsers(dest="verb", required=True)
    verbs.add_parser("facts", help="internal measurement").add_argument("note", type=Path)
    for name in ["request", "sign", "assess"]:
        verb = verbs.add_parser(name)
        verb.add_argument("artifact", type=Path)
        verb.add_argument("request", type=Path)
        if name == "request":
            verb.add_argument("roster", type=Path)
            for field in ["decision", "context", "expires"]:
                verb.add_argument("--" + field, required=True)
        else:
            verb.add_argument("folder", type=Path)
            verb.add_argument("--pin", required=True)
        if name == "sign":
            verb.add_argument("--role", required=True)
            verb.add_argument("--key", type=Path, required=True)
    args = parser.parse_args()
    if args.verb == "facts":
        print(json.dumps({"predicateType": CONTRACT, "predicate": check_note(args.note.read_bytes())}))
        return 0
    if args.verb == "request":
        return issue(args)
    raw = args.request.read_bytes()
    if digest(raw) != args.pin:
        raise ValueError("request differs from operator pin")
    plan = json.loads(raw, object_pairs_hook=unique)
    validate(plan)
    if digest(CLAUSE.read_bytes()) != plan["edition"] or digest(args.artifact.read_bytes()) != plan["artifact"]:
        raise ValueError("artifact or policy changed, request a new review")
    return sign(args, plan, raw) if args.verb == "sign" else assess(args, plan)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError, RecursionError) as exc:
        print(f"review unavailable: {exc}", file=sys.stderr)
        sys.exit(3)
