#!/usr/bin/env python3
"""Issue a pinned assessment review packet or check returned judgments."""

import argparse
from collections import Counter
from datetime import date, datetime, timezone
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


PACKET = "seikika-assessment-packet/v1"
RETURN = "seikika-assessment-return/v1"
RECEIPT = "seikika-assessment-receipt/v1"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def object_from(path):
    raw = path.read_bytes()
    value = json.loads(raw)
    require(isinstance(value, dict), f"expected a JSON object in {path}")
    return raw, value


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def fingerprint(value):
    return digest(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def git(repo, *arguments):
    process = subprocess.run(["git", "-C", str(repo), *arguments], capture_output=True, check=False)
    require(process.returncode == 0, "could not verify the review checkout with Git")
    return process.stdout


def git_id(value):
    return isinstance(value, str) and re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", value)


def changed_paths(repo, issued, current):
    before = issued["repository"]
    after = current["repository"]
    if before["tree"] == after["tree"]:
        return set()
    for revision in (before, after):
        commit = revision["commit"]
        require(git_id(commit), "invalid Git revision")
        tree = git(repo, "rev-parse", "--verify", f"{commit}^{{tree}}").decode().strip()
        require(tree == revision["tree"], "Git tree does not match the run manifest")
    return set(git(
        repo, "diff", "--name-only", "--no-renames", "-z", before["commit"], after["commit"],
    ).decode().split("\0")) - {""}


def repo_path(value):
    require(isinstance(value, str) and value and "\\" not in value, "invalid repository path")
    path = PurePosixPath(value)
    require(path.parts and not path.is_absolute() and ".." not in path.parts, "invalid repository path")
    return path.as_posix()


def evidence_paths(values):
    require(isinstance(values, list), "evidence paths must be a list")
    return {repo_path(value) for value in values}


def regular_file(repo, commit, path):
    entry = git(repo, "ls-tree", "--full-tree", "-z", commit, "--", f":(literal){path}")
    require(entry.split(b" ", 1)[0] in (b"100644", b"100755"),
            f"declared evidence is not a tracked regular file: {path}")


def snapshot(args):
    raw, queue = object_from(args.queue)
    _, manifest = object_from(args.manifest)
    scope = manifest["scope"]
    require(
        manifest["schemaVersion"] == 1
        and manifest["status"] == "checked"
        and manifest["exitCode"] == 0
        and manifest["outputSha256"] == digest(raw),
        "queue and successful run manifest must match",
    )
    require(
        scope["queue"] and scope["output"] == "json" and scope["withBriefs"]
        and scope["reviewer"] == args.reviewer and scope["rubric"] == "assessment-quality"
        and scope["action"] is None and not queue["invalid"]
        and not queue["unmatchedCampaignEntities"],
        "use an unfiltered assessment-quality queue with briefs and the assigned reviewer",
    )
    entities = scope["entities"]
    require(
        0 < len(entities) <= 20 and len(set(entities)) == len(entities)
        and (scope["limit"] is None or scope["limit"] >= len(entities))
        and set(queue["scope"]["entities"]) == set(entities)
        and all(queue["scope"][key] == scope[key] for key in ("action", "rubric", "campaign")),
        "provide an explicit cohort of 1 to 20 subjects and a sufficient queue limit",
    )
    repo = manifest.get("repository")
    require(
        isinstance(repo, dict) and repo.get("dirty") is False
        and git_id(repo.get("tree")) and git_id(repo.get("commit")),
        "review intake requires a clean Git checkout with commit and tree IDs",
    )
    rows = {row["entity"]: row for row in queue["queue"]}
    require(len(rows) == len(queue["queue"]) and rows.keys() <= set(entities), "invalid queue rows")
    source = {key: manifest[key] for key in (
        "repository", "mode", "binarySha256", "manifestSha256", "skippedConnectors", "outputSha256",
    )}
    source["campaign"] = scope["campaign"]
    if source["mode"] == "evidence":
        evidence = manifest.get("evidence")
        require(
            isinstance(evidence, dict) and evidence.get("mode") == "mixed"
            and evidence.get("manifestSha256") == source["manifestSha256"]
            and isinstance(evidence.get("planSha256"), str)
            and re.fullmatch("[0-9a-f]{64}", evidence["planSha256"]),
            "expected a mixed evidence plan digest bound to this manifest",
        )
        source["evidence"] = {key: evidence[key] for key in ("mode", "manifestSha256", "planSha256")}
    else:
        connectors = manifest.get("connectors", {})
        require(
            source["mode"] in ("live", "fixtures") and "evidence" not in manifest
            and isinstance(connectors, dict) and all(row["status"] != "reused" for row in connectors.values()),
            "unexpected capture mode or evidence metadata",
        )
    return source, rows, entities, queue["rubrics"]


def participants(row):
    names = [row["originalAssessor"], *row.get("originalContributors", [])]
    require(all(isinstance(name, str) and name.strip() for name in names), "unnamed original participant")
    return sorted({name.strip().lower() for name in names})


def item_fields(row):
    subject = row["versions"]["subject"]["current"]
    rubric = row["versions"]["rubric"]["current"]
    path = repo_path(row["assessmentPath"])
    relative = PurePosixPath(path)
    require(
        relative.parts[:1] == ("assessments",) and len(relative.parts) > 1
        and ".." not in relative.parts and "\\" not in path
        and relative.suffix in (".yml", ".yaml", ".json"),
        "invalid assessment path",
    )
    require(re.fullmatch("[0-9a-f]{12}", subject), "invalid subject version")
    require(re.fullmatch("[0-9a-f]{64}", rubric), "invalid rubric version")
    return {
        "entity": row["entity"], "assessedEntity": row["assessedEntity"],
        "subjectPath": repo_path(row["subjectPath"]), "reviewPath": path,
        "subjectHash": subject, "rubricHash": rubric,
        "originalParticipants": participants(row),
    }


def issue(args, source, rows, entities, rubrics):
    roles = {entity: "new" for entity in entities}
    if args.cohort:
        _, roles = object_from(args.cohort)
        require(roles.keys() == set(entities) and all(
            role in ("new", "returning", "control") for role in roles.values()
        ), "cohort roles must cover exactly the selected subjects")
    assignments = []
    controls = []
    for entity in entities:
        row = rows.get(entity, {})
        if roles[entity] == "control":
            controls.append({"entity": entity, "rowSha256": fingerprint(row)})
            continue
        require(row.get("action") == "independent-review", f"{entity} is unavailable to this reviewer")
        item = item_fields(row)
        require(args.reviewer.lower() not in item["originalParticipants"], f"{entity} has a conflict")
        brief = row["brief"]
        require(
            all(brief[key] == item[key] for key in ("entity", "subjectHash", "rubricHash"))
            and brief["file"] == item["reviewPath"],
            f"brief does not match {entity}",
        )
        rubric = brief.get("rubric") or rubrics[row["rubric"]]
        item["criteria"] = [criterion["name"] for criterion in rubric["criteria"]]
        item["role"] = roles[entity]
        item["facts"] = brief["facts"]
        item["citedPaths"] = sorted(evidence_paths(brief["facts"].get("cited", [])))
        item["id"] = fingerprint([args.reviewer, source, item])
        assignments.append(item)
    require(assignments, "cohort must include at least one review assignment")
    return {
        "format": PACKET, "reviewer": args.reviewer, "kind": args.kind,
        "source": source, "assignments": assignments,
        "rubric": rubric, "controls": controls,
    }


def assessment(packet, item, result, at):
    verdicts = result["verdicts"]
    require(isinstance(verdicts, list) and all(isinstance(vote, dict) for vote in verdicts),
            "verdicts must be a list of objects")
    require(Counter(vote["criterion"] for vote in verdicts) == Counter(item["criteria"]),
            "each criterion needs exactly one verdict")
    for vote in verdicts:
        require(vote.keys() <= {"criterion", "verdict", "reason", "suggestion"}, "unknown verdict field")
        require(vote["verdict"] in ("pass", "fail", "unsure"), "invalid verdict")
        require(isinstance(vote["reason"], str) and len(vote["reason"].strip()) >= 10,
                "each verdict needs a reason")
        if "suggestion" in vote or vote["verdict"] != "pass":
            require(isinstance(vote.get("suggestion"), str) and vote["suggestion"].strip(),
                    "fail or unsure needs a next step")
    reviewers = result.get("contributors", [])
    require(isinstance(reviewers, list) and all(isinstance(n, str) and n.strip() for n in reviewers),
            "invalid contributors")
    names = [name.strip() for name in reviewers]
    normalized = {name.lower() for name in names}
    require(
        len(normalized) == len(names) and packet["reviewer"].lower() not in normalized,
        "duplicate review contributors",
    )
    require(normalized.isdisjoint(item["originalParticipants"]), "original participant helped review")
    document = {
        "apiVersion": "seikika.com/assessment/v1",
        "entity": item["entity"], "rubric": "assessment-quality",
        "subjectHash": item["subjectHash"], "rubricHash": item["rubricHash"],
        "assessor": {"name": packet["reviewer"], "kind": packet["kind"]},
        "at": at, "verdicts": verdicts,
    }
    if names:
        document["contributors"] = names
    return document


def check_evidence(repo, commit, item, row, result, modified):
    original = evidence_paths(item["citedPaths"])
    current = evidence_paths(row["brief"]["facts"].get("cited", []))
    cited = evidence_paths(result.get("evidencePaths", []))
    require(original and original == current and cited,
            "tree changed without a complete evidence path comparison")
    prefix, _, _ = item["subjectPath"].rpartition("/assessments/")
    review = f"{prefix}/{item['reviewPath']}" if prefix else item["reviewPath"]
    protected = original | cited | {item["subjectPath"], review}
    changes = sorted(path for path in modified if any(
        path == evidence or path.startswith(evidence + "/") or evidence.startswith(path + "/")
        for evidence in protected
    ))
    require(not changes, f"review evidence changed: {', '.join(changes)}")
    for path in sorted(original | cited | {item["subjectPath"]}):
        regular_file(repo, commit, path)


def receive(args, source, rows, entities):
    _, packet = object_from(args.packet)
    _, returned = object_from(args.results)
    require(packet["format"] == PACKET and returned["format"] == RETURN, "unexpected packet or return format")
    require(packet["reviewer"] == returned["reviewer"] == args.reviewer, "verified reviewer does not match")
    assignments = {item["id"]: item for item in packet["assignments"]}
    controls = packet.get("controls", [])
    scoped = [item["entity"] for item in [*assignments.values(), *controls]]
    require(
        len(assignments) == len(packet["assignments"])
        and len(scoped) == len(set(scoped)) and set(scoped) == set(entities),
        "current queue must use the original explicit cohort",
    )
    require(packet["kind"] in ("agent", "person"), "invalid reviewer kind")
    require(all(source[key] == packet["source"][key] for key in (
        "mode", "binarySha256", "manifestSha256", "skippedConnectors", "campaign",
    )), "capture mode, checker, manifest, connector coverage or campaign changed")
    require(source.get("evidence") == packet["source"].get("evidence"), "evidence plan changed")
    modified = changed_paths(args.repo, packet["source"], source)
    raw_results = returned["results"]
    require(
        isinstance(raw_results, list) and all(isinstance(result, dict)
            and isinstance(result.get("assignmentId"), str) for result in raw_results),
        "returned results must carry assignment IDs",
    )
    ids = Counter(result["assignmentId"] for result in raw_results)
    result_rows = []
    for result in raw_results:
        identifier = result["assignmentId"]
        item = assignments.get(identifier)
        receipt = {"assignmentId": identifier}
        try:
            require(item is not None, "unknown assignment")
            require(ids[identifier] == 1, "duplicate result")
            row = rows.get(item["entity"], {})
            require(row.get("action") == "independent-review", "subject is no longer assigned for review")
            require(all(item[key] == value for key, value in item_fields(row).items()),
                    "subject, rubric, path or original participants changed")
            if modified:
                check_evidence(args.repo, source["repository"]["commit"], item, row, result, modified)
            document = assessment(packet, item, result, args.at)
            receipt.update(status="ready", path=item["reviewPath"], assessment=document)
        except (KeyError, TypeError, ValueError) as error:
            receipt.update(status="rejected", reason=str(error))
        result_rows.append(receipt)
    return {
        "format": RECEIPT, "reviewer": args.reviewer, "source": source,
        "results": result_rows, "unreturned": sorted(assignments.keys() - ids.keys()),
        "controls": [{
            "entity": item["entity"],
            "status": "unchanged" if item["rowSha256"] == fingerprint(rows.get(item["entity"], {})) else "changed",
        } for item in controls],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    issue_args = commands.add_parser("issue", help="build a packet from a scoped reviewer queue")
    issue_args.add_argument("--kind", choices=("agent", "person"), required=True)
    issue_args.add_argument("--cohort", type=Path, help="optional JSON map from subject ID to cohort role")
    receive_args = commands.add_parser("receive", help="produce a staging receipt against a fresh queue")
    receive_args.add_argument("--packet", type=Path, required=True)
    receive_args.add_argument("--results", type=Path, required=True)
    receive_args.add_argument("--repo", type=Path, default=Path.cwd(), help="Git repository for changed-tree checks")
    receive_args.add_argument("--at", type=date.fromisoformat, default=datetime.now(timezone.utc).date())
    for command in (issue_args, receive_args):
        command.add_argument("--queue", type=Path, required=True)
        command.add_argument("--manifest", type=Path, required=True)
        command.add_argument("--reviewer", required=True, help="reviewer identity verified by the operator")
    args = parser.parse_args()
    try:
        require(args.reviewer and args.reviewer == args.reviewer.strip(), "reviewer needs a name")
        source, rows, entities, rubrics = snapshot(args)
        if args.command == "issue":
            output = issue(args, source, rows, entities, rubrics)
        else:
            args.at = args.at.isoformat()
            output = receive(args, source, rows, entities)
        print(json.dumps(output, indent=2))
        if args.command == "receive" and (
            any(row["status"] == "rejected" for row in output["results"])
            or any(row["status"] == "changed" for row in output["controls"])
        ):
            return 1
        return 0
    except (OSError, KeyError, TypeError, ValueError) as error:
        print(f"assessment intake: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
