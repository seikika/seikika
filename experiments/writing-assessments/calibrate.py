"""Capture the precise scorecard options for a transparent, post-freeze diagnostic rerun."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess

from holdout import HERE, dump
from score import jsonl, labels


def option_line(help_text, flag):
    """Match the option in its declaration column; mentions in prose are not declarations."""
    for line in help_text.splitlines():
        declaration = re.split(r"\s{2,}", line.strip(), maxsplit=1)[0]
        if flag in re.findall(r"--[a-z][a-z0-9-]*", declaration):
            return line.strip()
    raise ValueError(f"Missing option declaration: {flag}")


def prepare(cli, output):
    help_text = subprocess.check_output([cli, "scorecard", "--help"], text=True)
    # The preceding --rule row mentions --outcome in its description.
    rule = option_line(help_text, "--rule")
    outcome = option_line(help_text, "--outcome")
    assert rule != outcome and outcome.startswith("--outcome ")
    gold = labels()
    all_rows = {r["id"]: r for s in "AB" for r in jsonl(HERE / "corpus" / f"{s}.jsonl")}
    rng = random.Random(71187)
    output.mkdir(exist_ok=True, parents=True)
    receipt = {"source": "seikika scorecard --help", "declaredRule": rule, "declaredOutcome": outcome,
               "changed": "F06 evidence now contains exact option definitions for --rule and --outcome; draft unchanged",
               "packets": {}}
    for shard in "AB":
        keys = [i for i in gold if gold[i]["shard"] == shard and gold[i]["family"] != "F06"]
        target = next(i for i in gold if gold[i]["shard"] == shard and gold[i]["family"] == "F06")
        keys = rng.sample(keys, 5) + [target]
        rng.shuffle(keys)
        rows = []
        for i in keys:
            item = dict(all_rows[i])
            item["id"] = hashlib.sha256(f"wq-calibration:{i}".encode()).hexdigest()[:12]
            if i == target:
                item["evidence"] = item["evidence"].split("Option table includes:")[0] + (
                    f"Option table includes: {rule} | {outcome}")
                receipt["packets"][shard] = {"frozenId": i, "calibrationId": item["id"]}
            rows.append(item)
        dump(output / f"{shard}.jsonl", rows)
    return receipt


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--receipt", type=Path, required=True)
    args = p.parse_args()
    if args.output.resolve() == (HERE / "corpus").resolve():
        p.error("Choose a separate directory; this is a post-freeze diagnostic.")
    args.receipt.write_text(json.dumps(prepare(args.cli.resolve(), args.output), indent=2) + "\n")
