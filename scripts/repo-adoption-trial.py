"""Exercise the package in disposable consumers with real connectors and synthetic reviews."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUBRIC = "repo-adoption-review"


def run(root, *args):
    return subprocess.run(
        args, cwd=root, check=True, stdout=subprocess.PIPE, text=True
    ).stdout


def install(root, *names):
    for name in names:
        run(root, "seikika", "vendor", ROOT / "packages" / name, "--portal", ".seikika")


def report(root, label, name="repo"):
    data = json.loads(run(root, "seikika", "report", ".seikika", "-o", "json"))
    card = data["scores"]["repo-adoption"]["portal:" + name]
    if name == "acme":
        files = data["scores"]["file-size"]
        assert {
            "file-size:services/payments/runtime/src/lib.rs",
            "file-size:web/src/app.ts",
        } <= files.keys(), files
    print(label, card["level"], list(card.get("evidence", {})), flush=True)
    assert set(card["rules"].values()) <= {"pass", "fail"}, card
    return card


def review(root, failed, *, repeated=False):
    # Synthetic judgments exercise the file reader. They never ship as operator evidence.
    brief = json.loads(
        run(
            root,
            "seikika",
            "assess",
            "brief",
            "portal:acme",
            "--portal",
            ".seikika",
            "--rubric",
            RUBRIC,
            "-o",
            "json",
        )
    )
    path = root / ".seikika" / brief["file"]
    path.parent.mkdir(parents=True, exist_ok=True)
    assessment = {key: brief[key] for key in ("entity", "subjectHash", "rubricHash")}
    assessment.update(
        apiVersion="seikika.com/assessment/v1",
        rubric=RUBRIC,
        assessor={"name": "fixture", "kind": "person"},
        at="2026-12-01",
        verdicts=[],
    )
    for item in brief["rubric"]["criteria"]:
        verdict = dict(
            criterion=item["name"],
            revision=item["revision"],
            verdict="pass",
            reason=f"Synthetic {item['name']} control for .seikika/seikika.yaml",
            quotes=[
                dict(
                    path=".seikika/seikika.yaml",
                    text="languages:"
                    if repeated or item["name"] == "scope"
                    else "package: packages/file-size",
                )
            ],
        )
        if failed and item["name"] == "scope":
            verdict.update(verdict="fail", suggestion="Run the missing web check.")
        assessment["verdicts"].append(verdict)
    path.write_text(json.dumps(assessment))
    run(root, "seikika", "assess", "check", ".seikika")
    return path


def starter(root):
    shutil.copytree(ROOT / "examples/repo-portal-starter", root / ".seikika")
    (root / "main.py").write_text("print(1)\n")
    run(root, "git", "init", "-q")
    run(root, "git", "add", ".")
    install(root, "repo-adoption")
    manifest = root / ".seikika/seikika.yaml"
    with manifest.open("a") as stream:
        stream.write("""
languages: {}
include:
  - package: packages/repo-adoption
    with: {portalName: repo}
""")
    first = report(root, "starter")
    assert first["level"] == "bronze"
    assert first["evidence"]["assigned-files"] == ["Python at main.py"], first
    assert first["rules"]["standards-for-standards"] == "fail"
    assert first["rules"]["execution-coverage"] == "fail"
    install(root, "meta-scoring")
    with manifest.open("a") as stream:
        stream.write("  - package: packages/meta-scoring\n")
    second = report(root, "starter with meta-scoring")
    assert second["rules"]["standards-for-standards"] == "pass"
    assert second["rules"]["current-assessment"] == "fail"


def nested(root):
    shutil.copytree(ROOT / "examples/nested-monorepo", root)
    run(root, "git", "init", "-q")
    run(root, "git", "add", ".")
    install(root, "repo-adoption", "file-size", "meta-scoring")
    # The helpers ship verbatim in the vendored package. Keep local Python in scope.
    with (root / ".gitattributes").open("a") as attributes:
        attributes.write(
            "\n.seikika/packages/file-size/inventory.py linguist-vendored\n.seikika/packages/file-size/tests/coverage.py linguist-vendored\n"
        )
    run(root, "git", "add", ".gitattributes")
    manifest = root / ".seikika/seikika.yaml"
    with manifest.open("a") as stream:
        stream.write("""
include:
  - package: packages/repo-adoption
    with: {portalName: acme}
  - package: packages/meta-scoring
  - package: packages/file-size
    with: {limit: 5, files: ["services/**/*.rs", "web/**/*.ts"]}
languages:
  profiles:
    Rust: {standards: {viaLanguage: [file-size]}}
""")
    manifest.write_text(
        manifest.read_text().replace(
            "name: acme,",
            "name: acme, expectedInventories: {file-size: enrolled.json},",
        )
    )
    roster = manifest.with_name("enrolled.json")
    subjects = [
        "file-size:services/payments/runtime/src/lib.rs",
        "file-size:web/src/app.ts",
    ]
    tracked = {"prefix": "file-size:", "include": ["services/**/*.rs", "web/**/*.ts"]}
    roster.write_text(json.dumps({"subjects": subjects, "tracked": tracked}))
    first = report(root, "missing web", "acme")
    assert first["evidence"]["assigned-files"] == ["TypeScript at web/src/app.ts"], (
        first
    )
    assert first["evidence"]["replayable-inputs"] == ["file-size"]
    assert first["rules"]["tested-standard"] == "fail"
    # The root uses the runtime's five-line boundary. Reuse both controls.
    runtime = root / "services/payments/runtime/.seikika"
    inputs = runtime / "fixtures/file-size.ndjson"
    rows = [json.loads(line) for line in inputs.read_text().splitlines()]
    rows[0]["data"]["lines"] = 5
    (root / ".seikika/fixtures/file-size.ndjson").write_text(
        "".join(json.dumps(row) + "\n" for row in rows)
    )
    shutil.copy(runtime / "standards.test.yaml", root / ".seikika")
    with manifest.open("a") as stream:
        stream.write("    TypeScript: {standards: {viaLanguage: [file-size]}}\n")
        stream.write("tests: [standards.test.yaml]\n")
    run(root, "seikika", "test", ".seikika")
    review(root, True)
    partial = report(root, "assigned but not run", "acme")
    assert partial["level"] == "silver" and list(partial["evidence"]) == [
        "component-coverage"
    ], partial
    assert (
        "scope: Run the missing web check." in partial["evidence"]["component-coverage"]
    )
    review(root, False, repeated=True)
    copied = report(root, "same excerpt for every verdict", "acme")
    assert copied["rules"]["current-assessment"] == "fail", copied
    path = review(root, False)
    healthy = report(root, "reviewed", "acme")
    assert healthy["level"] == "gold", healthy
    assert healthy["rules"]["assurance"] == "pass"
    roster.write_text(json.dumps({"subjects": subjects}))
    fixed = report(root, "fixed inventory", "acme")
    assert fixed["rules"]["execution-coverage"] == "pass"
    assert fixed["rules"]["assurance"] == "fail" and fixed["level"] == "silver"
    roster.write_text(json.dumps({"subjects": subjects, "tracked": tracked}))
    # A real review cannot mask a narrowed selector. Both paths remain assigned.
    original = manifest.read_text()
    manifest.write_text(original.replace(', "web/**/*.ts"', ""))
    missed = subprocess.run(
        ["seikika", "report", ".seikika", "-o", "json"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    assert missed.returncode == 1, missed.stderr
    result = json.loads(missed.stdout)
    assert result["coverage"]["file-size"]["missing"] == ["file-size:web/src/app.ts"]
    card = result["scores"]["repo-adoption"]["portal:acme"]
    assert card["rules"]["assigned-files"] == "pass", card
    assert card["rules"]["execution-coverage"] == "fail", card
    assert card["level"] == "silver", card
    manifest.write_text(original)
    assert report(root, "repeat", "acme") == healthy
    # A new language must block completion even while the graph hash is unchanged.
    (root / "importer.py").write_text("print(1)\n")
    run(root, "git", "add", "importer.py")
    changed = report(root, "new language", "acme")
    assert changed["level"] == "bronze" and changed["evidence"]["assigned-files"] == [
        "Python at importer.py"
    ]
    assert changed["rules"]["current-assessment"] == "pass"
    path.write_text(path.read_text().replace("languages:", "missing quote"))
    assert (
        report(root, "broken citation", "acme")["rules"]["current-assessment"] == "fail"
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        starter(Path(directory) / "starter")
        nested(Path(directory) / "nested")
