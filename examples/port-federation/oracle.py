#!/usr/bin/env python3
"""Compare a Port connector capture against independent reads of a disposable Port catalog."""

import argparse
import hashlib
import json
import os
import subprocess
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    """Keep credentials on the configured origin."""

    def redirect_request(self, *_args, **_kwargs):
        return None


class Port:
    def __init__(self, config):
        base = config.get("url", "https://api.port.io").rstrip("/")
        parsed = urlsplit(base)
        loopback = parsed.hostname in ("localhost", "127.0.0.1", "::1")
        if (
            (parsed.scheme != "https" and not (parsed.scheme == "http" and loopback))
            or not parsed.hostname or parsed.username is not None or parsed.query or parsed.fragment
        ):
            raise ValueError("Port URL requires HTTPS or loopback HTTP without embedded credentials")
        self.base = base if base.endswith("/v1") else base + "/v1"
        self.opener = build_opener(NoRedirect())
        self.token = None
        reply = self.request("access token", ("auth", "access_token"), body={
            "clientId": config["clientId"].strip(), "clientSecret": config["clientSecret"].strip()
        })
        self.token = reply["accessToken"]

    def request(self, description, path, *, body=None, query=None):
        url = self.base + "/" + "/".join(quote(part, safe="") for part in path)
        if query:
            url += "?" + urlencode(query)
        headers = {"Accept": "application/json"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        payload = None
        if body is not None:
            headers["Content-Type"] = "application/json"
            payload = json.dumps(body).encode()
        try:
            with self.opener.open(Request(url, data=payload, headers=headers), timeout=25) as response:
                result = json.load(response)
        except HTTPError as error:
            raise ValueError(f"Port {description} returned HTTP {error.code}") from None
        except (OSError, ValueError):
            raise ValueError(f"Port {description} failed") from None
        if result.get("ok") is False:
            raise ValueError(f"Port {description} returned an error envelope")
        return result

    def entities(self, blueprint):
        seen = set()
        rows = []
        body = {"limit": 1}
        while True:
            result = self.request(
                "blueprint search", ("blueprints", blueprint, "entities", "search"), body=body
            )
            rows.extend(result["entities"])
            cursor = result.get("next")
            if not cursor:
                return rows
            if cursor in seen or len(seen) == 10_000 or not result["entities"]:
                raise ValueError("Port search returned an invalid pagination sequence")
            seen.add(cursor)
            body["from"] = cursor


def select(records, kind, scope=None):
    return [r["data"]["item"] for r in records if r["kind"] == kind and r["data"]["subject"] == scope]


def unique(rows):
    indexed = {row["identifier"]: row for row in rows}
    if len(rows) != len(indexed):
        raise ValueError("duplicate upstream or connector identities")
    return indexed


def same(expected, actual, description):
    if expected != actual:
        raise ValueError(f"Port and Seikika disagree on {description}")


def entities(port, records, blueprint):
    reference = unique(port.entities(blueprint))
    captured = unique(select(records, "port-entity", blueprint))
    same(sorted(reference), sorted(captured), "entity identities")
    for identity, item in reference.items():
        # A scoped response is allowed to omit its blueprint.
        same(item.get("blueprint", blueprint), captured[identity]["blueprint"], "entity blueprint")
        for key in ("title", "properties", "relations", "team"):
            same(item.get(key), captured[identity].get(key), f"entity {key}")
    if reference:
        identity = next(iter(reference))
        by_id = port.request("get entity", ("blueprints", blueprint, "entities", identity))["entity"]
        same(identity, by_id["identifier"], "entity lookup")
        same(reference[identity].get("properties"), by_id.get("properties"), "search versus lookup")
        same(reference[identity].get("team"), by_id.get("team"), "ownership search versus lookup")


def compare(port, records, blueprints, include_workflows):
    captured = unique(select(records, "port-blueprint"))
    same(sorted(blueprints), sorted(captured), "blueprint identities")
    for blueprint in blueprints:
        by_id = port.request("get blueprint", ("blueprints", blueprint))["blueprint"]
        for key in ("title", "schema", "relations"):
            same(by_id.get(key), captured[blueprint].get(key), f"blueprint {key}")
        entities(port, records, blueprint)
        reference_cards = port.request("scorecards", ("blueprints", blueprint, "scorecards"))["scorecards"]
        same(unique(reference_cards), unique(select(records, "port-scorecard", blueprint)), "scorecard definitions")
    actions = port.request("actions", ("actions",), query={"version":"v2", "trigger_type":"self-service"})["actions"]
    observed = unique(select(records, "port-action"))
    same(sorted(unique(actions)), sorted(observed), "action identities")
    for action in actions:
        actual = observed[action["identifier"]]
        same(action["trigger"]["operation"], actual["operation"], "action operation")
        same(action.get("invocationMethod", {}).get("type"), actual["backendType"], "action backend")
    if include_workflows:
        workflows = unique(port.request("workflows", ("workflows",), query={"isDeleted": "false"})["workflows"])
        captured = unique(select(records, "port-action", "workflow"))
        same(sorted(workflows), sorted(captured), "workflow identities")
        for identifier, workflow in workflows.items():
            same(workflow["workflowVersionIdentifier"], captured[identifier]["version"], "workflow version")


def compare_publication(port, source, installation):
    report = json.loads(source.read_text(encoding="utf-8"))
    same(report["format"], "seikika-report/v1", "report format")
    same(report["fixtures"], False, "live report requirement")
    same(report["skippedConnectors"], [], "complete report requirement")
    subjects = {"action": "portaction", "blueprint": "portblueprint", "entity": "portentity", "scorecard": "portscorecard"}
    count = 0
    for kind, prefix in subjects.items():
        card = f"port-{kind}-implementation"
        for subject, score in report["scores"].get(card, {}).items():
            if not subject.startswith(f"{prefix}:{installation}/") or score["level"] == "skipped":
                continue
            key = json.dumps([report["portal"], card, subject], ensure_ascii=False, separators=(",", ":"))
            identifier = "seikika-" + hashlib.sha256(key.encode()).hexdigest()
            live = port.request("published assessment", ("blueprints", "seikikaAssessment", "entities", identifier))["entity"]
            same(live["identifier"], identifier, "published assessment identity")
            for field, expected in {
                "portal": report["portal"], "installation": installation, "subject": subject,
                "scorecard": card, "level": score["level"], "snapshot": report["snapshot"],
                "rules": score.get("rules") or {},
            }.items():
                same(live["properties"][field], expected, f"published assessment {field}")
            count += 1
    if not count:
        raise ValueError("the report has no Port scores for the configured installation")
    return count


def capture(binary, args, config):
    environment = {**os.environ, "SEIKIKA_CONNECTOR_CONFIG": json.dumps(config)}
    proc = subprocess.run([binary, *args], env=environment, capture_output=True, text=True, timeout=180, check=False)
    if proc.returncode:
        raise ValueError(f"Port connector {args[0]} exited {proc.returncode}")
    return [json.loads(line) for line in proc.stdout.splitlines()]


def run_state(run):
    status = run["status"]
    if status == "COMPLETED":
        status = run["result"]
    if status == "IN_PROGRESS" and run.get("pendingExecution") is True:
        return "pending"
    return {
        "PENDING": "pending", "WAITING_FOR_APPROVAL": "pending", "WAITING_FOR_INPUT": "pending",
        "IN_PROGRESS": "running", "CANCELLING": "running", "SUCCESS": "succeeded",
        "FAILURE": "failed", "FAILED": "failed", "CANCELLED": "cancelled", "CANCELED": "cancelled",
    }[status]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="seikika-connector-port")
    parser.add_argument("--blueprint", action="append", required=True, help="One or more dedicated canary blueprints")
    parser.add_argument("--include-workflows", action="store_true", help="Compare modern workflow discovery.")
    parser.add_argument("--existing-run", help="Compare an already-created run. This harness never submits an action.")
    parser.add_argument("--workflow-run", action="store_true", help="The existing ID belongs to a newer Port workflow.")
    parser.add_argument("--expected-status", help="Check the existing run at a specific upstream status.")
    parser.add_argument("--expected-state", choices=["pending", "running", "succeeded", "failed", "cancelled"],
                        help="Check the Seikika state you expect from the observed Port outcome.")
    parser.add_argument("--published-report", type=Path, help="Verify the Port rows published from this live report.")
    parser.add_argument("--record", type=Path, help="Save connector NDJSON to a new local file after comparison")
    args = parser.parse_args()
    if (args.workflow_run or args.expected_status or args.expected_state) and not args.existing_run:
        parser.error("--workflow-run, --expected-status, and --expected-state require --existing-run")
    published = 0
    try:
        config = json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"])
        config["blueprints"] = args.blueprint
        config["includeWorkflows"] = args.include_workflows
        records = capture(args.binary, ["capture"], config)
        port = Port(config)
        compare(port, records, args.blueprint, args.include_workflows)
        if args.existing_run:
            branch, key = ("workflows", "workflowRun") if args.workflow_run else ("actions", "run")
            body = port.request("get existing run", (branch, "runs", args.existing_run))[key]
            command = ["capture-run", args.existing_run] + (["--workflow"] if args.workflow_run else [])
            capture_run = capture(args.binary, command, config)[0]["data"]
            same(args.existing_run, capture_run["portRunId"], "run identity")
            same(body["status"], capture_run["portStatus"], "run status")
            same(run_state(body), capture_run["state"], "run state")
            if args.expected_status:
                same(args.expected_status, body["status"], "expected upstream run status")
            if args.expected_state:
                same(args.expected_state, capture_run["state"], "expected Seikika run state")
        if args.published_report:
            published = compare_publication(port, args.published_report, config["installation"])
        if args.record:
            descriptor = os.open(args.record, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(descriptor, "w", encoding="utf-8") as output:
                for record in records:
                    output.write(json.dumps(record, ensure_ascii=False, separators=(",", ":")) + "\n")
    except (KeyError, TypeError, ValueError, OSError, subprocess.TimeoutExpired) as error:
        detail = str(error) if isinstance(error, ValueError) and type(error) is ValueError else type(error).__name__
        parser.exit(1, f"Port Oracle failed: {detail}\n")
    print(f"Port Oracle matched {len(records)} records over {len(args.blueprint)} selected blueprints.")
    if published:
        print(f"Port Oracle verified {published} published assessment rows.")


if __name__ == "__main__":
    main()
