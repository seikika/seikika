"""Compare pre-edit lookup with independent report snapshots across merges and controlled edits."""

import argparse
import ast
from tempfile import TemporaryDirectory
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import time

import yaml

from agent_trial import prepare

ROOT = Path(__file__).resolve().parents[2]
GUIDE = "npm/site/src/content/docs/operators/compiled-skills.md"
SCHEMA = "crates/seikika-model/schema/manifest.schema.json"
PACKAGE = "npm/report-ui/package.json"
MERGES = [
    ("#198", "ac0522c9", [(GUIDE, ".seikika/writing")]),
    ("#202", "a5d9f656", [(PACKAGE, ".seikika/edit-package")]),
    (
        "#204",
        "a41a4021",
        [(SCHEMA, ".seikika/edit-schema"), (GUIDE, ".seikika/writing")],
    ),
]


def git(root, *args):
    return subprocess.run(
        ["git", *args], cwd=root, text=True, capture_output=True, check=True
    ).stdout.strip()


def missing_history(root):
    """The replayed merges, or their first parents, that this clone does not have."""
    missing = []
    for _, merge, _ in MERGES:
        for rev in (merge, merge + "^1"):
            found = subprocess.run(
                ["git", "cat-file", "-e", rev + "^{commit}"],
                cwd=root,
                capture_output=True,
            )
            if found.returncode != 0:
                missing.append(rev)
    return missing


def run(binary, cwd, *args, expected=0):
    proc = subprocess.run(
        [binary, *args],
        cwd=cwd,
        env=dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(binary.parent)),
        text=True,
        capture_output=True,
        timeout=90,
    )
    if proc.returncode != expected:
        raise ValueError(
            (cwd, args, proc.returncode, proc.stdout[-500:], proc.stderr[-800:])
        )
    return proc.stdout


def pre(binary, root, path, portal):
    return json.loads(
        run(binary, root, "skills", "preflight", path, "--portal", portal)
    )


def snapshot(binary, root, portal, path):
    with TemporaryDirectory() as report:
        run(binary, root, "report", portal, "-o", "web", "--out", report)
        data = json.loads((Path(report) / "report.json").read_text())
    entities = {
        eid for eid, e in data["entities"].items() if e["fields"].get("path") == path
    }
    cards = []
    for name, scores in data["scores"].items():
        for eid in sorted(entities.intersection(scores)):
            score, card = scores[eid], data["scorecards"][name]
            cards.append(
                {
                    "name": name,
                    "entity": eid,
                    "owner": card["owner"],
                    "track": card.get("track"),
                    "level": score["level"],
                    "rules": score.get("rules", {}),
                }
            )
    campaigns = sorted(
        name
        for name, campaign in data.get("campaigns", {}).items()
        if entities.intersection(campaign.get("entities", {}))
    )
    rubrics, briefs = [], []
    for definition in data.get("rubrics", {}).values():
        field = definition.get("scopeField")
        for eid in entities.intersection(data["catalog"].get(definition["kind"], [])):
            if field and not data["entities"][eid]["fields"].get(field):
                continue
            name = definition["name"]
            brief = json.loads(
                run(
                    binary,
                    root,
                    "assess",
                    "brief",
                    eid,
                    "--portal",
                    portal,
                    "--rubric",
                    name,
                    "-o",
                    "json",
                )
            )
            rubrics.append(name)
            briefs.append(
                {
                    "entity": eid,
                    "rubric": name,
                    "criteria": [c["name"] for c in brief["rubric"]["criteria"]],
                    "subjectHash": brief["subjectHash"],
                    "evidenceInputs": brief["facts"].get("writingInputs", []),
                }
            )
    return {
        "scorecards": cards,
        "campaigns": campaigns,
        "rubrics": sorted(set(rubrics)),
        "briefs": briefs,
    }


def compare(case, prediction, observed):
    expected = {v["name"] for v in observed["scorecards"] if v["level"] != "skipped"}
    skipped = {v["name"] for v in observed["scorecards"] if v["level"] == "skipped"}
    simplified = {
        key: [
            {
                k: v[k]
                for k in (
                    "name",
                    "entity",
                    "state",
                    "owner",
                    "track",
                    "ci",
                    "evidenceInputs",
                    "next",
                )
                if k in v
            }
            for v in prediction[key]
        ]
        for key in ("scorecards", "campaigns", "rubrics")
    }
    by_name = {x["name"]: x for x in prediction["scorecards"]}
    mismatches = []
    for row in observed["scorecards"]:
        p = by_name.get(row["name"])
        if p is None:
            continue
        if row["level"] != "skipped":
            got_rules = {v["name"] for v in p["rules"]}
            if got_rules != set(row["rules"]):
                mismatches.append(
                    {
                        "name": p["name"],
                        "property": "rules",
                        "expected": sorted(row["rules"]),
                        "found": sorted(got_rules),
                    }
                )
        for k in ("track", "owner"):
            if p.get(k) != row.get(k):
                mismatches.append(
                    {
                        "name": p["name"],
                        "property": k,
                        "expected": row[k],
                        "found": p.get(k),
                    }
                )
    for actual in observed["briefs"]:
        for proposed in prediction["rubrics"]:
            if proposed["name"] == actual["rubric"] and proposed["state"] == "applies":
                if [c["name"] for c in proposed["criteria"]] != actual["criteria"]:
                    mismatches.append(
                        {"name": actual["rubric"], "property": "criteria"}
                    )
                if proposed.get("evidenceInputs") is not None and sorted(
                    proposed["evidenceInputs"]
                ) != sorted(actual["evidenceInputs"]):
                    mismatches.append(
                        {"name": actual["rubric"], "property": "evidenceInputs"}
                    )
    summaries = {}
    for key, truth in [
        ("scorecards", expected),
        ("campaigns", set(observed["campaigns"])),
        ("rubrics", set(observed["rubrics"])),
    ]:
        active = {r["name"] for r in simplified[key] if r["state"] == "applies"}
        pending = {r["name"] for r in simplified[key] if r["state"] == "pending"}
        summaries[key] = {
            "activeCorrect": sorted(active & truth),
            "missed": sorted(truth - active - pending),
            "wronglyActive": sorted(active - truth),
            "deferredApplicable": sorted(pending & truth),
            "deferredOther": sorted(pending - truth),
        }
    return {
        **case,
        "before": {
            "existing": prediction["existing"],
            "sourceRevision": prediction["sourceRevision"],
            "collections": prediction["collections"],
            "manifestDigest": prediction.get("manifestDigest"),
            "ciReportActions": prediction.get("ciReportActions", []),
            **simplified,
        },
        "after": observed,
        "expectedSkipped": sorted(skipped),
        "agreement": summaries,
        "metadataMismatches": mismatches,
    }


# The kinds the core declares in every portal since D01M91JBXQ58ZQ5ECCKPE4DJB9W, and the core
# connector that feeds each record. A portal from before then declared some of them itself, which
# today's binary refuses (reserved.redeclared).
RESERVED = {"Assessment": "seikika-assessments/assessment"}
# Keys builtin:workspace stopped reading when it was split by audience
# (docs/design/workspace-debundling.md).
MAINTAINER_KEYS = {
    "skills",
    "connectors",
    "agentDocs",
    "plugins",
    "standardPackages",
    "schemas",
    "schemaSources",
    "examples",
    "pages",
    "pageReview",
    "siteDir",
}
SHARED_KEYS = {"root", "exclude", "lastChange"}


def current_connectors(doc):
    """Keep historical source names and selectors when replaying maintainer jobs."""
    changed = False
    for c in doc.get("connectors") or []:
        cfg = c.get("config") or {}
        if c.get("package") == "builtin:workspace":
            if not MAINTAINER_KEYS & cfg.keys():
                continue
            if set(cfg) - MAINTAINER_KEYS - SHARED_KEYS - {"crates"}:
                continue
        elif c.get("package") != "builtin:maintainer":
            continue
        options = {k: v for k, v in cfg.items() if k not in {"root", "crates"}}
        c["package"] = "builtin:runner"
        c["config"] = {
            "name": c["name"],
            "root": cfg.get("root", "."),
            "localOnly": True,
            "jobs": [
                {
                    "name": kind,
                    "command": ["seikika-maintainer-facts", kind],
                    "kinds": [kind],
                    "jsonArg": options,
                }
                for kind in c["records"]
            ],
        }
        changed = True
    return changed


def current_contract(root):
    """Rewrite a historical checkout's portals as today's portals write them. Moved workspace keys
    go to local jobs (current_connectors). Declarations of reserved kinds
    (docs/design/reserved-kinds.md) drop the kind and the connector that fed it, and keep its
    relations as an extension of the core's kind, so the rules that read them still do."""
    for path in sorted((root / ".seikika").rglob("*.y*ml")):
        doc = yaml.safe_load(path.read_text())
        if not isinstance(doc, dict):
            continue
        moved = current_connectors(doc)
        kinds = doc.get("kinds") if isinstance(doc.get("kinds"), list) else []
        dropped = [k for k in kinds if k.get("name") in RESERVED and "fields" in k]
        if not dropped:
            if moved:
                path.write_text(yaml.safe_dump(doc, sort_keys=False))
            continue
        doc["kinds"] = [k for k in kinds if k not in dropped]
        feeders = {
            s.removeprefix("connector:")
            for k in dropped
            for s in k.get("identityFrom", [])
        }
        doc["connectors"] = [
            c for c in doc.get("connectors", []) if c.get("name") not in feeders
        ]
        for k in dropped:
            if not k.get("relations"):
                continue
            doc.setdefault("kindExtensions", []).append(
                {
                    "kind": k["name"],
                    "namespace": "replay",
                    "owner": doc.get("portal", {}).get("owner", "group:maintainers"),
                    "relations": k["relations"],
                    "map": [
                        {
                            "from": RESERVED[k["name"]],
                            "id": r["id"],
                            "set": "{}",
                            "relations": r["relations"],
                        }
                        for r in k.get("map", [])
                        if r.get("relations")
                    ],
                }
            )
        path.write_text(yaml.safe_dump(doc, sort_keys=False))


def checkout(root, rev):
    git(root, "checkout", "--quiet", "--force", "--detach", rev)
    current_contract(root)


def historical(binary, temp):
    root = temp / "history"
    git(
        ROOT,
        "clone",
        "--quiet",
        "--local",
        "--shared",
        "--no-checkout",
        str(ROOT),
        str(root),
    )
    rows = []
    for pr, merge, paths in MERGES:
        parent, merged = (git(root, "rev-parse", rev) for rev in (merge + "^1", merge))
        checkout(root, parent)
        before = [pre(binary, root, p, portal) for p, portal in paths]
        checkout(root, merged)
        for (path, portal), prediction in zip(paths, before, strict=True):
            if not git(root, "diff", "--name-only", parent, merged, "--", path):
                raise ValueError(f"unchanged historical path: {path}")
            observed = snapshot(binary, root, portal, path)
            if not observed["scorecards"]:
                raise ValueError(f"missing report subject for {path}")
            case = {
                "case": pr,
                "path": path,
                "portal": portal,
                "firstParent": parent,
                "merged": merged,
            }
            rows.append(compare(case, prediction, observed))
            if pr == "#204" and path == GUIDE:
                rows.append(
                    compare(
                        {**case, "case": "#204 recheck after policy/subject changed"},
                        pre(binary, root, path, portal),
                        observed,
                    )
                )
    # Remove just the page while preserving its registered review inputs.
    # This controlled creation checks a real post-merge policy, independently
    # of the historical case in which that policy did not yet exist.
    target = root / GUIDE
    saved = target.read_bytes()
    target.unlink()
    proposal = pre(binary, root, GUIDE, ".seikika/writing")
    target.write_bytes(saved)
    rows.append(
        compare(
            {
                "case": "#204 controlled recreation under registered rubric",
                "path": GUIDE,
                "portal": ".seikika/writing",
                "merged": merged,
            },
            proposal,
            snapshot(binary, root, ".seikika/writing", GUIDE),
        )
    )
    target.write_bytes(saved.replace(b"---\n", b"---\ndraft: true\n", 1))
    draft = snapshot(binary, root, ".seikika/writing", GUIDE)
    if draft["rubrics"] or proposal["rubrics"][0]["state"] != "pending":
        raise ValueError(
            "A draft at a registered path must remain a deferral until publication is known."
        )
    rows.append(
        compare(
            {
                "case": "#204 controlled draft under the same rubric",
                "path": GUIDE,
                "portal": ".seikika/writing",
                "merged": merged,
            },
            proposal,
            draft,
        )
    )
    target.write_bytes(saved)
    # #204's new consumer rehearsal applies a path exemption in a disposable
    # downstream checkout. Replay the policy literal from that merged source.
    command_before = git(
        root, "show", "a41a4021^1:examples/standard-skill-consumer/verify.py"
    )
    command_after = git(
        root, "show", "a41a4021:examples/standard-skill-consumer/verify.py"
    )
    edits = [
        args
        for node in ast.walk(ast.parse(command_after))
        if isinstance(node, ast.Call)
        and isinstance(node.func, ast.Attribute)
        and node.func.attr == "replace"
        and len(node.args) == 2
        and all(
            isinstance(v, ast.Constant) and isinstance(v.value, str) for v in node.args
        )
        and "exempt: {src/generated.py:" in (args := [v.value for v in node.args])[1]
    ]
    if len(edits) != 1 or "exempt: {src/generated.py:" in command_before:
        raise ValueError(
            "The pinned historical test no longer identifies one new exemption."
        )
    before_text, after_text = edits[0]
    merged = git(root, "rev-parse", "a41a4021")
    parent = git(root, "rev-parse", "a41a4021^1")
    work = temp / "published-consumer"
    checkout(root, parent)
    shutil.copytree(root / "examples/standard-skill-consumer", work)
    run(binary, work, "vendor", str(root / "packages/file-size"), "--portal", ".")
    path = "src/generated.py"
    (work / path).write_text(
        (work / "src/receipt.py").read_text() + "# generated file exceeds the limit\n"
    )
    flat = pre(binary, work, path, ".")
    portal = work / "seikika.yaml"
    portal.write_text(portal.read_text().replace(before_text, after_text))
    checkout(root, merged)
    run(binary, work, "vendor", str(root / "packages/file-size"), "--portal", ".")
    actual = snapshot(binary, work, ".", path)
    for label, proposal in [
        ("prior policy", flat),
        ("refreshed policy", pre(binary, work, path, ".")),
    ]:
        rows.append(
            compare(
                {
                    "case": "#204 downstream rehearsal, " + label,
                    "path": path,
                    "portal": ".",
                    "firstParent": parent,
                    "merged": merged,
                },
                proposal,
                actual,
            )
        )
    return rows


def synthetic(binary, temp):
    root = temp / "consumer"
    prepare(root, binary)
    workflows = root / ".github/workflows"
    workflows.mkdir(parents=True)
    (workflows / "check.yml").write_text("""name: Orchard checks
on: [pull_request]
jobs:
  size:
    runs-on: ubuntu-latest
    steps:
      - uses: seikika/seikika/actions/report@v0.2.1
        with: {portal: '.', mode: check, baseline: results.json}
  observe:
    runs-on: ubuntu-latest
    steps:
      - uses: seikika/seikika/actions/report@v0.2.1
        with: {portal: '.', mode: report}
""")
    path = "src/fees.py"
    all_cards = (root / "seikika.yaml").read_text()
    # Make both includes select the future path, and keep a controlled collector exclusion.
    policy = root / "seikika.yaml"
    policy.write_text(
        all_cards.replace(
            "files: [src/**/*.py]",
            "files: [src/**/*.py]\n      exclude: [src/ignored.py]",
        )
    )
    target = root / path
    original = target.read_bytes()
    target.unlink()
    pred = pre(binary, root, path, ".")
    target.write_bytes(original)
    yield compare(
        {"case": "dual candidate before first save", "path": path},
        pred,
        snapshot(binary, root, ".", path),
    )
    pred = pre(binary, root, path, ".")
    target.write_text(
        "def fee(total):\n    return 0 if total == 0 else max(2, total // 100)\n"
    )
    yield compare(
        {"case": "dual existing; same-size behavior fix", "path": path},
        pred,
        snapshot(binary, root, ".", path),
    )
    # Record an actual ratchet regression, independently from the declared membership.
    run(binary, root, "report", ".", "--baseline", "results.json", "--update")
    target.write_text(target.read_text() + "# padding\n" * 2)
    verdict_file = root / "ratchet.json"
    run(
        binary,
        root,
        "report",
        ".",
        "--baseline",
        "results.json",
        "--verdict",
        str(verdict_file),
        expected=1,
    )
    verdict = json.loads(verdict_file.read_text())
    row = compare(
        {"case": "regression crosses billing limit only", "path": path},
        pred,
        snapshot(binary, root, ".", path),
    )
    row["ratchet"] = {k: verdict[k] for k in ("exitCode", "regressions")}
    actions = pred["ciReportActions"]
    if {a["job"] for a in actions} != {"size", "observe"}:
        raise ValueError(("literal report actions missing", actions))
    for action in actions:
        expected = 1 if action["job"] == "size" else 0
        argv = shlex.split(action["command"])
        if argv[0:2] != ["seikika", "report"] or action["canFailJob"] != bool(expected):
            raise ValueError(("invalid gate forecast", action))
        run(binary, root, *argv[1:], expected=expected)
    row["replayedActions"] = {"size": 1, "observe": 0}
    yield row
    pre_change = pre(binary, root, path, ".")
    policy.write_text(
        policy.read_text().replace(
            "limit: 3",
            "limit: 3\n      exempt: {src/fees.py: published codegen contract}",
        )
    )
    obs = snapshot(binary, root, ".", path)
    yield compare(
        {"case": "intentional assignment drift after preflight", "path": path},
        pre_change,
        obs,
    )
    yield compare(
        {"case": "same file after exemption refresh", "path": path},
        pre(binary, root, path, "."),
        obs,
    )
    ignored = "src/ignored.py"
    before = pre(binary, root, ignored, ".")
    (root / ignored).write_text("def ignored():\n    return True\n")
    yield compare(
        {"case": "future collector exclusion", "path": ignored},
        before,
        snapshot(binary, root, ".", ignored),
    )

    gated = "src/gated.py"
    package = root / "packages/file-size/fragments/file-size.yaml"
    template = package.read_text()
    selector = 'appliesTo: "!(entity.path in ${param:exempt})"'
    if selector not in template:
        raise ValueError("Expected the file-size selector.")
    package.write_text(template.replace(selector, 'appliesTo: "entity.lines > 2"'))
    before = pre(binary, root, gated, ".")
    (root / gated).write_text("# code-generation header\ndef fn():\n    return 1\n")
    actual = snapshot(binary, root, ".", gated)
    yield compare(
        {"case": "content-based selector before first save", "path": gated},
        before,
        actual,
    )
    yield compare(
        {"case": "content-based selector resolves after save", "path": gated},
        pre(binary, root, gated, "."),
        actual,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, default=ROOT / "target/debug/seikika")
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    missing = missing_history(ROOT)
    if missing:
        shallow = git(ROOT, "rev-parse", "--is-shallow-repository") == "true"
        sys.exit(
            f"replay: this {'shallow ' if shallow else ''}clone lacks {', '.join(missing)}, the "
            "merges it replays; run `git fetch --unshallow` (or fetch those commits), then rerun"
        )
    start = time.monotonic()
    with TemporaryDirectory() as tmp:
        rows = historical(a.binary.resolve(), Path(tmp))
        controls = list(synthetic(a.binary.resolve(), Path(tmp)))
    result = {
        "history": rows,
        "controls": controls,
        "elapsedSeconds": round(time.monotonic() - start, 3),
    }
    a.out.write_text(json.dumps(result, indent=2) + "\n")
    # Keep the measured disagreements in the receipt, then fail any new mismatch.
    drift = {
        "#204 downstream rehearsal, prior policy",
        "intentional assignment drift after preflight",
    }
    for row in rows + controls:
        a = row["agreement"]
        expected_rubric_miss = row["case"] == "#204" and row["path"] == GUIDE
        if row["metadataMismatches"] or a["rubrics"]["missed"] != (
            ["writing-quality"] if expected_rubric_miss else []
        ):
            raise SystemExit(
                f"Unexpected rubric or metadata disagreement: {row['case']}"
            )
        if any(a[key]["missed"] for key in ("scorecards", "campaigns")):
            raise SystemExit(f"Unexpected missing assignment: {row['case']}")
        if any(a[key]["wronglyActive"] for key in a) and row["case"] not in drift:
            raise SystemExit(f"Unexpected positive claim: {row['case']}")
    for row in controls:
        if (
            row["case"] == "dual candidate before first save"
            and len(row["agreement"]["scorecards"]["activeCorrect"]) != 2
        ):
            raise SystemExit(
                "Path-only selectors should resolve before the first save."
            )
        if (
            row["case"] == "content-based selector before first save"
            and not row["agreement"]["scorecards"]["deferredApplicable"]
        ):
            raise SystemExit("A content-dependent selector was not deferred.")
        if row["case"] == "future collector exclusion" and not any(
            c["state"] == "excluded" for c in row["before"]["collections"]
        ):
            raise SystemExit("The excluded future file was not identified.")
