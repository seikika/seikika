"""Narrow collectors for the generated transfer fixtures only."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

COMMANDS = {
    "eslint": [
        "--no-config-lookup",
        "--no-inline-config",
        "--rule",
        "no-debugger:error",
        "--format",
        "json",
    ],
    "biome": ["lint", "--only=suspicious/noDebugger", "--reporter=json"],
}
VERSIONS = {"eslint": "v10.16.0", "biome": "Version: 2.6.10"}


def profile(tool):
    data = dict(
        adapter=sha256(Path(__file__).read_bytes()).hexdigest(),
        python=sys.version,
        tool=tool,
    )
    if tool in COMMANDS:
        version = subprocess.check_output(
            [os.environ[tool.upper()], "--version"], text=True
        ).strip()
        if version != VERSIONS[tool]:
            raise ValueError(version)
        data.update(
            version=version,
            arguments=COMMANDS[tool],
            node=subprocess.check_output(["node", "-v"], text=True).strip(),
        )
    return json.dumps(data, sort_keys=True)


def javascript(tool, path):
    # A suppression can hide a real statement. Withhold even ambiguous marker strings.
    if "biome-ignore" in path.read_text():
        return {}
    run = subprocess.run(
        [os.environ[tool.upper()], *COMMANDS[tool], path.name],
        cwd=path.parent,
        capture_output=True,
        timeout=15,
    )
    data = json.loads(run.stdout)
    if tool == "eslint":
        (result,) = data
        findings = result["messages"]
        if (
            result["filePath"] != str(path)
            or result["suppressedMessages"]
            or result["fatalErrorCount"]
            or result["errorCount"] != len(findings)
            or any(item["ruleId"] != "no-debugger" for item in findings)
        ):
            return {}
    else:
        findings = data["diagnostics"]
        summary = data["summary"]
        if (
            summary["unchanged"] != 1
            or summary["skipped"]
            or summary["diagnosticsNotPrinted"]
            or summary["errors"] != len(findings)
            or any(
                item["category"] != "lint/suspicious/noDebugger"
                or item["location"]["path"] != path.name
                for item in findings
            )
        ):
            return {}
    return (
        {"statements": len(findings)} if run.returncode == int(bool(findings)) else {}
    )


def pod(path):
    # The fixtures contain one JSON document generated from a dict. No admission or cluster queries.
    obj = json.loads(path.read_bytes())
    if obj.get("kind") != "Pod" or obj.get("apiVersion") != "v1":
        return {}
    value = obj["spec"].get("automountServiceAccountToken")
    return {"automount": value} if isinstance(value, bool) else {}


if __name__ == "__main__":
    source = Path(os.environ["SEIKIKA_SUBJECT"])
    tool = sys.argv[1]
    if tool == "pod":
        contract, facts = "pod-token", pod(source)
    else:
        contract, facts = "debugger-count", javascript(tool, source)
    print(
        json.dumps(
            dict(
                predicateType=f"https://example.org/evidence/{contract}/v1",
                predicate=facts,
            )
        )
    )
