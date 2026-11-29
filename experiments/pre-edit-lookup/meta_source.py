"""Rehearse a standard's first save against the published meta-scoring package."""

import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from replay import ROOT, pre, run


def verify(binary, root):
    portal = ".seikika"
    standards = root / portal / "standards"
    standards.mkdir(parents=True)
    (standards / "existing.yaml").write_text("{}\n")
    run(binary, root, "vendor", str(ROOT / "packages/meta-scoring"), "--portal", portal)
    (root / portal / "seikika.yaml").write_text(
        "apiVersion: seikika.com/v1alpha1\n"
        "portal: {name: consumer, owner: 'group:team', seikika: '0.2'}\n"
        "include: [standards/*.yaml, {package: packages/meta-scoring}]\n"
    )
    path = ".seikika/standards/readiness.yaml"
    candidate = pre(binary, root, path, portal)
    assert any(
        row["name"] == "meta-rule"
        and row["state"] == "pending"
        and row["entity"] is None
        for row in candidate["scorecards"]
    )
    assert (
        pre(binary, root, ".seikika/fixtures/other.yaml", portal)["standardSource"]
        is None
    )
    (root / path).write_text(
        "scorecards:\n  - name: readiness\n    kind: Scorecard\n"
        "    owner: group:team\n    levels: [bronze]\n    rules:\n"
        "      - {name: documented, level: bronze, check: 'entity.described'}\n"
    )
    saved = pre(binary, root, path, portal)
    card = "scorecard:consumer/readiness"
    rule = "rule:consumer/readiness/documented"
    located = {
        d["pointer"]: d["entities"] for d in saved["standardSource"]["definitions"]
    }
    assert located == {"/scorecards/0": [card], "/scorecards/0/rules/0": [rule]}
    assert {
        (r["name"], r["entity"]) for r in saved["rubrics"] if r["state"] == "applies"
    } == {("rule-quality", rule), ("scorecard-quality", card)}
    report_dir = root / "report"
    run(binary, root, "report", portal, "-o", "web", "--out", report_dir)
    report = json.loads((report_dir / "report.json").read_text())
    assigned = {
        (name, entity)
        for name, scores in report["scores"].items()
        for entity in (rule, card)
        if entity in scores and scores[entity]["level"] != "skipped"
    }
    assert {
        (r["name"], r["entity"]) for r in saved["scorecards"] if r["state"] == "applies"
    } == assigned
    assert report["scores"]["meta-rule"][rule]["rules"]["tested"] == "fail"
    skipped = json.loads(
        run(
            binary,
            root,
            "skills",
            "preflight",
            path,
            "--portal",
            portal,
            "--skip",
            "meta-catalog",
        )
    )
    assert all(not d["entities"] for d in skipped["standardSource"]["definitions"])
    assert not skipped["scorecards"]
    # Moving a declaration from an include to the root must transfer its assignments.
    definition = (root / path).read_text()
    (root / path).write_text("{}\n")
    manifest = root / portal / "seikika.yaml"
    with manifest.open("a") as stream:
        stream.write(definition)
    moved = pre(binary, root, str(manifest.relative_to(root)), portal)
    assert {d["record"] for d in moved["standardSource"]["definitions"]} == {rule, card}
    assert not pre(binary, root, path, portal)["standardSource"]["definitions"]
    unrelated = root / "same-name.yaml"
    unrelated.write_text(definition)
    assert pre(binary, root, unrelated.name, portal)["standardSource"] is None
    print(
        "Prospective, saved, unrelated and skipped lookups agreed with the consumer report. The untested rule failed."
    )


if __name__ == "__main__":
    binary = ROOT / "target/debug/seikika"
    os.environ["PATH"] = str(binary.parent) + os.pathsep + os.environ["PATH"]
    with TemporaryDirectory() as tmp:
        verify(binary, Path(tmp))
