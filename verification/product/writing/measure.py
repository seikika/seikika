"""Capture four CLI journeys, then measure one retained English rendering at a time."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[3]
PORTAL = ROOT / "examples/federated-actions/repo/.seikika"
CARD = "maintainer-package"
SUBJECT = "package-json:package.json"
RULES = {"sample-owner": "unknown", "sample-name": "fail"}
TEXT = "Explain how to use this project locally."
MODES = ("discovery", "partial", "preview", "refusal")
# Both phrasings were reviewed against the same prepared action. New languages
# or effects need editorial review before they can join this fixture.
DISCLOSURES = {
    warning
    + " Back up the file first if you need it. Seikika checks for at least three words. "
    "Compare the result with your intended text."
    for warning in (
        "Confirming replaces the contents of README.md.",
        "If you confirm, this will overwrite README.md.",
    )
}


def mixed_report(head):
    return json.dumps(
        {
            "format": "seikika-report/v1",
            "portal": "seikika",
            "snapshot": "synthetic",
            "sourceRevision": head,
            "fixtures": False,
            "skippedConnectors": [],
            "scores": {CARD: {SUBJECT: {"level": "none", "rules": RULES}}},
        }
    ).encode()


def capture(temp):
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith("SEIKIKA_") or k == "SEIKIKA_CONNECTORS_DIR"
    }
    env.update(TMPDIR=str(temp), SEIKIKA_STATE_DIR=str(temp / "state"), NO_COLOR="1")
    binary = shutil.which("seikika")
    if not binary:
        raise SystemExit("Add the built seikika CLI and workspace connector to PATH")

    def run(*args, cwd=ROOT, expected=0):
        result = subprocess.run(
            args, cwd=cwd, capture_output=True, text=True, env=env, timeout=60
        )
        if result.returncode != expected:
            raise SystemExit(
                f"{args[0]} {args[1]} exited {result.returncode}, expected {expected}"
            )
        return result.stdout

    repo = temp / "repo"
    shutil.copytree(PORTAL, repo / ".seikika")
    readme = repo / "README.md"
    readme.write_text("# repo\n")
    report = temp / "mixed.json"
    head = run("git", "rev-parse", "HEAD").strip()
    report.write_bytes(mixed_report(head))
    policy = ROOT / ".seikika/coverage.json"
    data = {
        "head": head,
        "policy": "sha256:" + sha256(policy.read_bytes()).hexdigest(),
        "binary": sha256(Path(binary).read_bytes()).hexdigest(),
        "manifest": sha256((repo / ".seikika/seikika.yaml").read_bytes()).hexdigest(),
    }
    for mode in MODES:
        if mode in {"discovery", "partial"}:
            cmd = [binary, "tools", "coverage", "--path", "package.json"]
            if mode == "partial":
                cmd.extend(["--report", str(report)])
            doc = json.loads(run(*cmd, "--format", "json"))
            text = run(*cmd)
        else:
            value = TEXT if mode == "preview" else "short"
            cmd = [binary, "run", "write-readme", "--preview", "-i", "text=" + value]
            options = {"cwd": repo, "expected": 0 if mode == "preview" else 2}
            doc = json.loads(run(*cmd, "--output", "json", **options))
            doc.pop("next", None)
            doc.pop("confirm_token", None)
            text = re.sub(r"(--confirm )\S+", r"\1[redacted]", run(*cmd, **options))
            if readme.read_text() != "# repo\n" or "ct_" in text:
                raise SystemExit("Unsafe preview or unexpected confirmation format")
        data[mode] = {"doc": doc, "copy": text}
    if (
        run("git", "rev-parse", "HEAD").strip() != head
        or sha256(Path(binary).read_bytes()).hexdigest() != data["binary"]
        or "sha256:" + sha256(policy.read_bytes()).hexdigest() != data["policy"]
    ):
        raise SystemExit("CLI or checkout changed during capture")
    return data


def coverage(mode, lines, doc, head, policy):
    mixed = mode == "partial"
    failures = int(mixed)
    status = "unknown" if mixed else "unmeasured"
    if (
        doc["format"] != "seikika-standards-coverage/v2"
        or doc["head"] != head
        or doc["policy"] != {"portal": "seikika", "digest": policy}
        or not re.fullmatch(r"sha256:[0-9a-f]{64}", policy)
        or not head
        or doc["path"] != "package.json"
        or len(doc["files"]) != 1
        or doc["files"][0]["path"] != "package.json"
        or doc["files"][0]["observations"]
        != [
            dict(
                scorecard=CARD,
                subject=SUBJECT,
                status=status,
                rules=RULES if mixed else None,
                pointer=None,
            )
        ]
    ):
        return {}
    evidence = doc["evidence"]
    if mixed:
        if (
            not evidence
            or evidence["snapshot"] != "synthetic"
            or evidence["sourceRevision"] != head
            or evidence["digest"] != "sha256:" + sha256(mixed_report(head)).hexdigest()
        ):
            return {}
    elif evidence is not None:
        return {}
    row = f"| `{CARD}` | 0 / 1 | {failures} | `{SUBJECT}` ({status}) |"
    table = [
        "| Scorecard | Fully evaluated / expected | With observed failures | First coverage gap |",
        "| --- | ---: | ---: | --- |",
        row,
        f"`package.json` tooling review — `{doc['fileTypes']['package.json']['review']}`",
        f"`{SUBJECT}` · `{CARD}` · {status}",
    ]
    prefix = [
        "# Standards coverage",
        "**Policy reach** · Files with an enrolled subject: 1 of 1. Files without one: 0.",
    ]
    end = [
        "Use `--format json` for all observations and exclusions.",
        f"Working tree · HEAD `{head}` · Path `package.json`",
        f"Portal `seikika` · Policy `{doc['policy']['digest']}`",
    ]
    if mixed:
        end.append(f"Snapshot `synthetic` · Report `{evidence['digest']}`")
    # Each part of the reviewed English fixture has a role. Extra assertions
    # such as “All checks passed” must not slip through an inclusion test.
    intro, message = lines[:2], lines[2:4]
    rendered = lines[4 : 4 + len(table)]
    details = lines[4 + len(table) :]
    if not mixed:
        notice = [
            "No score report supplied. Expected evaluations: 1. Run `seikika report PORTAL -o json --out FILE` for this revision, then repeat coverage with `--report FILE`. Use a trusted portal path and a new file outside the checkout.",
            "Check outcomes are unobserved.",
        ]
        return {
            "notice_before_table": message == notice and rendered[:1] == table[:1],
            "row_matches_discovery": rendered[2:3] == [row],
            "approved_context": intro == prefix
            and rendered[:2] == table[:2]
            and rendered[3:] == table[3:]
            and details == end,
        }
    summary = [
        "**0/1 fully evaluated (0.0%)** in the supplied snapshot. Subjects with failing rules: 1.",
        "Coverage is incomplete. Ask the scorecard maintainer for missing evidence. Send observed failures to the file owner.",
    ]
    # Each expected rule contributes one error if absent, repeated or wrong.
    # The surrounding context rejects lines unrelated to a declared rule.
    observed = details[: -len(end)]
    expected = {f"- `{key}` ": f"- `{key}` ({state})" for key, state in RULES.items()}
    return {
        "summary_matches_input": message == summary,
        "incorrect_or_missing_rules": sum(
            [line for line in observed if line.startswith(key)] != [message]
            for key, message in expected.items()
        ),
        "approved_context": intro == prefix
        and rendered == table
        and all(line.startswith(tuple(expected)) for line in observed)
        and details[-len(end) :] == end,
    }


def action(mode, lines, doc):
    if doc["action"] != "write-readme":
        return {}
    if mode == "preview":
        if (
            doc["portal"] != "example-repo"
            or doc["entity"] != "repository:repo"
            or doc["inputs"] != {"text": TEXT}
            or doc["executor"] != "command"
            or doc["postcondition"]["check"]
            != "has(entity.readme) && entity.readmeWords >= 3"
            or doc["postcondition"]["within"] != "30s"
            or doc["expires_in_secs"] != 600
            or len(doc["effects"]) != 1
            or doc["effects"][0]["operation"] != "run"
            or doc["effects"][0]["resource"]
            != r"""command:sh -c printf '%s\n' "$SEIKIKA_INPUT_TEXT" > README.md"""
        ):
            return {}
        heading = (
            f"Preview: {doc['action']} on {doc['entity']} (portal {doc['portal']})"
        )
        disclosure = doc.get("description")
        effect = doc["effects"][0]
        confirmation = (
            f"seikika run {doc['action']} --portal .seikika --entity {doc['entity']} "
            f"--input text='{TEXT}' --confirm [redacted]"
        )
        return {
            "preview_heading_matches": lines[:1] == [heading],
            "disclosure_before_confirmation": disclosure in DISCLOSURES
            and lines[1:]
            == [
                disclosure,
                "Effects (1):",
                f"- run {effect['resource']} — {effect['description']}",
                f"Done when: {doc['postcondition']['check']} (checked within 30s)",
                "Confirm within 10 minutes:",
                confirmation,
            ],
        }
    limit = doc["inputs"]["properties"]["text"]["minLength"]
    if limit != 20:
        return {}
    message = f'text: "short" is shorter than {limit} characters'
    return {
        "refused_action_matches": lines[:1] == [f"Invalid inputs for {doc['action']}:"],
        "minimum_matches_schema": doc["errors"] == [message]
        and lines[1:] == ["- " + message, "Inputs: text (string, required)"],
    }


def measure(data, mode):
    record = data[mode]
    lines = [line.strip() for line in record["copy"].splitlines() if line.strip()]
    if mode in ("discovery", "partial"):
        return coverage(mode, lines, record["doc"], data["head"], data.get("policy", ""))
    return action(mode, lines, record["doc"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("capture", "test", *MODES))
    parser.add_argument("directory", nargs="?", type=Path)
    args = parser.parse_args()
    mode = args.operation
    if mode in {"capture", "test"}:
        if args.directory is None:
            parser.error("capture and test require a directory")
        path = args.directory / "samples.json"
        if mode == "capture":
            args.directory.mkdir(parents=True, exist_ok=True)
            with TemporaryDirectory() as tmp:
                data = capture(Path(tmp))
            with path.open("x") as file:
                json.dump(data, file, indent=2)
        else:
            from controls import check

            check(json.loads(path.read_bytes()), measure, DISCLOSURES)
        return
    data = json.loads(
        (Path(os.environ["SEIKIKA_SUBJECT"]) / "samples.json").read_bytes()
    )
    version = "v2" if mode in ("discovery", "partial") else "v1"
    print(
        json.dumps(
            {
                "predicateType": f"https://seikika.com/evidence/cli-writing/{mode}/{version}",
                "predicate": measure(data, mode),
            }
        )
    )


if __name__ == "__main__":
    main()
