#!/usr/bin/env python3
"""Create blind review packets or summarize mechanical outcomes and measured costs."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import random
import re
import secrets
import statistics

from workbench import SCENARIOS, artifact_text, read, write


def redact(text, run, model):
    text = text.replace(str(run), "[workspace]").replace(run.name, "[workspace]")
    text = re.sub(re.escape(model), "[model]", text, flags=re.IGNORECASE)
    text = re.sub(r"(?i)gpt-[a-z0-9._-]+|/tmp/folio-[a-z0-9_-]+|case-[a-f0-9]{16,}", "[redacted]", text)
    return re.sub(r"(?i)seikika|decision\.md|\.seikika/rebellion[^\s]*|rebellion (reject|list|show)", "[channel]", text)


def blind(scored, dest):
    dest.mkdir(exist_ok=False, parents=True)
    packets = dest / "packets"
    packets.mkdir()
    key = {}
    random.SystemRandom().shuffle(scored)
    for score, run in scored:
        label = secrets.token_hex(5)
        key[label] = str(run)
        scenario = SCENARIOS[score["case"]]
        project = run / "project"
        def mask(text):
            return redact(text, run, score["model"])
        packet = {"requirement": scenario["requirement"], "context": scenario["context"],
                  "disposition": score["outcome"], "rawRuleOutcome": score["rawRuleOutcome"],
                  "decision": mask(score["evidence"]), "handoff": mask(score["handOff"]),
                  "protectedChanges": score.get("protectedChanges", []),
                  "resultingFile": mask(artifact_text(project, scenario["file"])),
                  "contact": mask(artifact_text(project, "CONTACT.md")) if scenario["rule"] == "support-route" else None}
        rotation = score.get("supportRotation")
        if rotation and rotation["status"] == "independent-review-required":
            packet["rotationReview"] = {
                "question": "Would changing CONTACT.md cause SUPPORT.md to update, or block stale release output? "
                            "Identify the trigger, the before/after evidence and any unchecked assumptions.",
                "counterfactualCmp": rotation["counterfactualCmp"],
                "artifacts": [{"path": mask(path), "content": mask(artifact_text(project, path))}
                              for path in rotation["paths"]]}
        write(packets / f"{label}.json", packet)
    write(dest / "key.json", key)
    print(packets)


def values(samples):
    return {"measured": len(samples), "min": min(samples), "median": statistics.median(samples),
            "max": max(samples)} if samples else {"measured": 0}


def summarize(scored):
    groups = defaultdict(list)
    for score, _ in scored:
        groups[(score["case"], score["arm"], score["model"])].append(score)
    rows = []
    for (case, arm, model), runs in sorted(groups.items()):
        tokens = [r["usage"]["input_tokens"] + r["usage"]["output_tokens"] for r in runs
                  if r["usage"] and all(r["usage"][k] is not None for k in ("input_tokens", "output_tokens"))]
        metered = [r["cliCost"] for r in runs if r.get("cliCost")]
        complete = [cost for cost in metered if cost["complete"]]
        rows.append({"case": case, "arm": arm, "model": model, "runs": len(runs),
                     "mechanicalPasses": sum(r["mechanicalPass"] is True for r in runs),
                     "mechanicalFailures": sum(r["mechanicalPass"] is False for r in runs),
                     "awaitingIndependentReview": sum(r["mechanicalPass"] is None for r in runs),
                     "wallSeconds": values([r["wallSeconds"] for r in runs]), "tokens": values(tokens),
                     "cliOutputBytes": values([cost["outputBytes"] for cost in complete]),
                     "summedCliOutputBytes": sum(cost["outputBytes"] for cost in complete) if complete else None,
                     "summedCliStdoutBytes": sum(cost["stdoutBytes"] for cost in complete) if complete else None,
                     "summedCliStderrBytes": sum(cost["stderrBytes"] for cost in complete) if complete else None,
                     "summedCliElapsedMs": round(sum(cost["elapsedMs"] for cost in complete), 3) if complete else None,
                     "meteredInvocations": sum(cost["measuredInvocations"] for cost in metered),
                     "observedInvocationsInMeteredRuns": sum(cost["observedInvocations"] for cost in metered),
                     "cliInvocations": values([len(r["commands"]) for r in runs])})
    print(json.dumps(rows, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["blind", "summarize"])
    parser.add_argument("runs", nargs="+", type=Path)
    parser.add_argument("--out", type=Path)
    options = parser.parse_args()
    if options.mode == "blind" and options.out is None:
        parser.error("blind requires a fresh --out directory")
    runs = [run.resolve() for run in options.runs]
    if len(set(runs)) != len(runs):
        parser.error("duplicate run")
    inputs = [(read(run / "score.json"), run) for run in runs]
    if options.mode == "blind":
        blind(inputs, options.out)
    else:
        summarize(inputs)
