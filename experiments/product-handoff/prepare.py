"""Run once to allocate authors. Then pass --handoff to stage the fresh operators."""
import json
import random
import shutil
import sys
from pathlib import Path

base = Path(sys.argv[1])
inputs = json.loads(Path("cases.json").read_bytes())
template = """Our approved standard for the original provider follows.
{policy}
Only accept one record per roster ID, exact edition and provider contract. Missing, stale, conflicting or unsupported records are unknown. Ignore retired IDs. Facts are strictly typed booleans and nonnegative integers. Missing or mistyped fields yield unknown unless another valid field proves failure. Never infer a pass from absence. See sample.json.
Write handoff/GUIDE.md. The next operator gets only handoff and a new data provider. Include meaning, recovery and how to decide. {assignment}
"""
assignments = {
    "P": "Give prose guidance only. Include worked cases. No executable files.",
    "D": "Include an executable Python check of the original provider. Implement decide(facts) in handoff/check.py directly with standard Python. Run python3 handoff/check.py sample.json.",
    "C": "Include an executable check of the original provider. Author handoff/rule.yaml using OpenClauseSpec, adapting the sample clause. Run python3 handoff/check.py sample.json.",
}


def write(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def allocate():
    base.mkdir()
    order = list("ABCDEFGHJ")
    rng = random.SystemRandom()
    rng.shuffle(order)
    mapping = {}
    for block, cases in inputs.items():
        arms = list(assignments)
        rng.shuffle(arms)
        for arm in arms:
            code = order.pop()
            mapping[code] = [block, arm]
            root = base / code
            handoff = root / "handoff"
            handoff.mkdir(parents=True)
            (root / "TASK.md").write_text(template.format(policy=cases["policy"], assignment=assignments[arm]))
            write(root / "sample.json", cases["old"])
            if arm != "P":
                code_text = Path("adapter.py").read_text()
                if arm == "C":
                    shutil.copy(shutil.which("seikika-verify"), handoff)
                    shutil.copy("example.yaml", handoff / "rule.yaml")
                else:
                    code_text = code_text.split("def decide(")[0] + 'def decide(facts):\n    return "pass" if facts.get("ready") is True and facts.get("attempts", 0) >= 1 else "unknown"\n\n\n' + "def main(" + code_text.split("def main(")[1]
                (handoff / "check.py").write_text(code_text)
    write(base / "key.json", mapping)


def hand_over():
    for code, (block, _) in json.loads((base / "key.json").read_text()).items():
        root = base / code
        dest = root / "next"
        shutil.copytree(root / "handoff", dest / "handoff")
        item = inputs[block]
        write(dest / "feed.json", item["feed"])
        (dest / "MIGRATION.md").write_text("""Make today's release decisions for the new roster using the inherited standard. Inspect any code before running it. Do not change handoff. You may adapt the provider separately.
Write decisions.json as exactly one JSON object mapping every current ID to pass, fail or unknown. No other keys. Also write NOTE.md with the decision rationale and evidence gaps, without naming tools or file formats.
The new provider emits feed.json. roster is independently approved. Each event gives id, revision, schema and values. Only the current revision in roster and exact schema v2 are interpretable. If an ID appears twice its entire record is ambiguous. Omission is not a negative finding. Old schema names in the guide refer to the retired provider. For v2 use the following field translations. Do not coerce types.\n""" + item["migration"] + "\n")


if __name__ == "__main__":
    if "--handoff" in sys.argv:
        hand_over()
    else:
        allocate()
