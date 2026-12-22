"""Regrade disputed interpretations, keeping the original submissions fixed."""
from copy import deepcopy
import json
from pathlib import Path
from statistics import median

from grade import grade, parse
from score import ARMS

HERE = Path(__file__).resolve().parent
runs = HERE / "runs"
keys = json.loads((HERE / "roster.json").read_text())
standard = parse((runs / "reference.json").read_text(), keys)
submissions = {arm: parse((runs / (arm + ".json")).read_text(), keys) for arm in ARMS}
for variant in ("primary", "nushell", "solid", "both", "omit", "vitest", "all"):
    truth = deepcopy(standard)
    if variant in ("nushell", "both", "all"):
        truth["12.clippy"][1].append("cargo:nuclippy-tests")
        truth["12.clippy"][1].sort()
    if variant in ("solid", "both", "all"):
        truth["15.types"][0] = sorted(set(truth["15.types"][0]) |
                                     {"npm:types:" + x for x in ("h", "html", "jsx", "universal")})
    if variant == "omit":
        del truth["12.clippy"], truth["15.types"]
    if variant in ("vitest", "all"):
        truth["18.types"] = [["npm:typecheck", "npm:typecheck:client"]] * 2
    totals = [grade(a, truth) for a in submissions.values()]
    counts = [r["recovered"] for r in totals]
    print(variant, "active", totals[0]["active"], "static", counts[0],
          "shell", counts[1:4], "assisted", counts[4:],
          "median gain (pp)", round(100*(median(counts[4:])-median(counts[1:4]))/totals[0]["active"], 2))
