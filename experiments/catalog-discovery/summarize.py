"""Recompute mechanical search observations; qualitative grades are recorded separately."""
import argparse
import json
from pathlib import Path
import re


def summarize(folder):
    assignment = json.loads((folder / "assignment.json").read_text())
    rows = []
    seen = set()
    for seat in assignment:
        key = seat["key"]
        if key in seen:
            raise ValueError(f"duplicate key: {key}")
        seen.add(key)
        log = [json.loads(line) for line in (folder / "logs" / (key + ".jsonl")).read_text().splitlines()]
        if [row["n"] for row in log] != list(range(1, len(log) + 1)) or len(log) > 8:
            raise ValueError(f"invalid ledger for {key}")
        collector = [row for row in log if re.search(r"(?<![\w-])catalog-evidence(?![\w-])", row["command"])]
        if collector and seat["condition"] == "plain":
            raise ValueError(f"unexpected collector command in plain session: {key}")
        rows.append({"case":seat["goal"], "condition":seat["condition"], "key":key,
                     "commands":len(log), "payloadCharacters":sum(len(row["response"]) for row in log),
                     "commandsNamingCollector":len(collector),
                     "boundedOutputs":sum("[7,000-character desk limit]" in row["response"] for row in log),
                     "nonzeroExits":[row["n"] for row in log if row["exit"] != 0]})
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(summarize(parser.parse_args().folder), indent=2))
