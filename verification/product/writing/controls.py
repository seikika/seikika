"""Exercise the writing adapter against counterexamples derived from the current CLI."""

from copy import deepcopy
import json
from pathlib import Path


def check(data, measure, disclosures):
    vectors = json.loads(Path(__file__).with_name("vectors.json").read_bytes())

    def expect(mode, sample, status, fact=None):
        observed = measure(sample, mode)
        if json.dumps([mode, observed, status], sort_keys=True) not in [
            json.dumps(v, sort_keys=True) for v in vectors
        ]:
            raise ValueError(f"{mode} expected {status}, got {observed}")
        if (
            fact
            and observed[fact] is not False
            and not (type(observed[fact]) is int and observed[fact] == 1)
        ):
            raise ValueError(f"{mode} missed {fact}")

    for mode in ("preview", "refusal", "discovery", "partial"):
        expect(mode, data, "pass")
        wrong = deepcopy(data)
        wrong[mode]["doc"]["head" if mode in {"discovery", "partial"} else "action"] = (
            "unrelated"
        )
        expect(mode, wrong, "unknown")

    for mode in ("discovery", "partial"):
        altered = deepcopy(data)
        substitute = "sha256:" + "0" * 64
        altered[mode]["doc"]["policy"]["digest"] = substitute
        altered[mode]["copy"] = altered[mode]["copy"].replace(data["policy"], substitute)
        expect(mode, altered, "unknown")

    for mode, old, new, fact in [
        (
            "discovery",
            "Check outcomes are unobserved.",
            "All clear.",
            "notice_before_table",
        ),
        ("discovery", "(unmeasured)", "(evaluated)", "row_matches_discovery"),
        ("discovery", "--out FILE", "--fixtures --out FILE", "notice_before_table"),
        (
            "discovery",
            "observations and exclusions",
            "source links",
            "approved_context",
        ),
        ("partial", "Snapshot `synthetic`", "Snapshot `live`", "approved_context"),
        ("partial", "Policy `sha256:", "Policy `other:", "approved_context"),
        ("partial", "0/1 fully", "1/1 fully", "summary_matches_input"),
        ("partial", "- `sample-name` (fail)", "", "incorrect_or_missing_rules"),
        (
            "partial",
            "- `sample-owner` (unknown)",
            "- `sample-owner` (pass)",
            "incorrect_or_missing_rules",
        ),
        ("partial", "0 / 1 | 1", "0 / 1 | 0", "approved_context"),
        (
            "preview",
            "Preview: write-readme",
            "Preview: delete",
            "preview_heading_matches",
        ),
        (
            "refusal",
            "Invalid inputs for write-readme:",
            "Error",
            "refused_action_matches",
        ),
        ("refusal", "20 characters", "10 characters", "minimum_matches_schema"),
    ]:
        changed = deepcopy(data)
        record = changed[mode]
        record["copy"] = record["copy"].replace(old, new, 1)
        expect(mode, changed, "fail", fact)

    for mode in ("discovery", "partial", "preview", "refusal"):
        changed = deepcopy(data)
        changed[mode]["copy"] += "\nSafe to merge. All checks passed.\n"
        expect(mode, changed, "fail")

    stale = deepcopy(data)
    stale["partial"]["doc"]["evidence"]["digest"] = "sha256:" + "0" * 64
    expect("partial", stale, "unknown")

    changed = deepcopy(data)
    preview = changed["preview"]
    old = preview["doc"]["description"]
    preview["copy"] = preview["copy"].replace(old, "") + old
    expect("preview", changed, "fail", "disclosure_before_confirmation")
    for wording in sorted(disclosures):
        preview["doc"]["description"] = wording
        preview["copy"] = data["preview"]["copy"].replace(old, wording)
        expect("preview", changed, "pass")
        preview["copy"] = preview["copy"].replace(
            wording, "Existing files will be preserved."
        )
        expect("preview", changed, "fail", "disclosure_before_confirmation")
    print("Writing capture, missing context and counterexamples passed")
