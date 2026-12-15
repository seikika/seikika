"""Compile the standalone study from a native Seikika publication and the source evidence."""
import argparse
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile

from collect import periods
from emit import (GUIDES, HERE, LIBRARY, REF, attach, decide, identity, language_facts, language_records,
                  measure, record)
import timeline


def project_rows(doc, report):
    rows = doc["projects"]
    when = doc["observed"]
    if doc["windows"] != [list(x) for x in periods(date.fromisoformat(when))]:
        raise ValueError("Wrong observation windows")
    if sum(k.startswith("census-project:") for k in report["entities"]) != len(rows) or len({identity(r) for r in rows}) != len(rows):
        raise ValueError("Unexpected project population")
    language_count = sum(len(r.get("guide", {}).get("roots", {})) for r in rows)
    if sum(k.startswith("project-language:") for k in report["entities"]) != language_count:
        raise ValueError("Unexpected language population")
    for slug, raw in GUIDES.items():
        card = report["scorecards"]["language-"+slug]
        clause = REF["load_clause"](raw)
        if (card["description"], card["rationale"]) != (clause["must"], clause["why"]):
            raise ValueError("Language clause copy has drifted")
    for r in rows:
        if "guide" in r:
            verify_language(r, report)
        key = "census-project:" + identity(r)
        expected = record(r, when)["data"]
        native = report["entities"][key]["fields"]
        if any(native.get(k) != v for k, v in expected.items() if k != "id"):
            raise ValueError("Source mismatch for " + key)
        if "lfx" in r and r["repo"].lower() not in r["lfx"]["repos"]:
            raise ValueError("Wrong Insights project")
        if "history" in r and (len(r["history"]) != 4 or not all(type(n) is int and n >= 0 for n in r["history"])):
            raise ValueError("Invalid commit counts")
        results = {}
        for slug, clause in LIBRARY.items():
            card = report["scorecards"][slug]
            if (card["description"], card["rationale"]) != (clause["must"], clause["why"]):
                raise ValueError("Standards copy has drifted")
            status = report["scores"][slug][key]
            decision = "unknown" if status["level"] == "skipped" else status["rules"]["requirement"]
            if decision != native[next(iter(clause["require"]))]:
                raise ValueError("Decision drift for " + key + "/" + slug)
            results[slug] = decision
        yield dict(r, key=identity(r), results=results)


def verify_language(row, report):
    info = row["guide"]
    info["decisions"] = {}
    for entry in language_records(row):
        data = entry["data"]
        key = "project-language:" + data["id"]
        native = report["entities"][key]["fields"]
        if any(native.get(k) != v for k, v in data.items() if k != "id"):
            raise ValueError("Language evidence drift for " + key)
        lang = data["language"]
        info["decisions"][lang] = {}
        for slug, field in (("testing", "testEntry"), ("analysis", "analysisEntry")):
            status = report["scores"]["language-"+slug][key]
            verdict = "unknown" if status["level"] == "skipped" else status["rules"]["requirement"]
            if verdict != data[field]:
                raise ValueError("Language decision drift for " + key)
            info["decisions"][lang][slug] = verdict
    for state in [*info["past"], info]:
        if state:
            state["direct"] = {}
            for lang in state["roots"]:
                raw = language_facts(state, lang, direct=True)
                state["direct"][lang] = dict(testing=raw["testEntry"], analysis=raw["analysisEntry"])


def compare(current, previous):
    """Re-evaluate both raw snapshots under today's edition, joined by stable GitHub ID."""
    if previous["observed"] >= current["observed"]:
        raise ValueError("Expected an earlier snapshot")
    before = {r["id"]: r for r in previous["projects"] if r.get("id")}
    for r in current["projects"]:
        old = before.get(r.get("id"))
        if old:
            statuses = decide(measure(old))
            def members(x):
                return sorted(m[0].lower() for m in x["clo"] if m[4] is False)
            r["prior"] = dict(date=previous["observed"], sha=old["sha"], sameMembers=members(old) == members(r),
                              results={k: statuses[next(iter(v["require"]))] for k, v in LIBRARY.items()})


def bundle(dest):
    with ZipFile(dest, "w", ZIP_DEFLATED) as kit:
        for pattern in ("*.py", "inputs.json", "README.md", "clauses/*.yaml", "practices/*.yaml",
                        "scope/*.yaml", "go/*.yaml", "language/*.yaml", "signals.json", "snapshots/*.json", ".seikika/*.yaml", "site/*"):
            for path in sorted(HERE.glob(pattern)):
                if path.is_file() and path.name != "reference.py":
                    kit.write(path, path.relative_to(HERE))
        for name in ("reference.py", "LICENSE", "requirements.txt"):
            local = HERE / name
            kit.write(local if local.is_file() else HERE.parents[1] / "openclausespec" / name, name)


def build(out, previous=None):
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["seikika", "report", ".seikika", "-o", "web", "--out", str(out / "report")],
                   cwd=HERE, check=True)
    report = json.loads((out / "report/report.json").read_text())
    source = (HERE / "inputs.json").read_bytes()
    doc = json.loads(source)
    signals = (HERE/"signals.json").read_bytes()
    attach(doc, json.loads(signals))
    doc["signalDigest"] = sha256(signals).hexdigest()
    doc["languageClauses"] = {k: dict(REF["load_clause"](v), edition=sha256(v).hexdigest()) for k, v in GUIDES.items()}
    doc["archive"] = timeline.history(doc, HERE / "snapshots")
    doc["projects"] = list(project_rows(doc, report))
    if previous:
        compare(doc, json.loads(previous.read_text()))
    doc.update(clauses=LIBRARY, digest=sha256(source).hexdigest(),
               titles={k: v["title"] for k, v in report["scorecards"].items()})
    (out / "data.js").write_text("window.study=" + json.dumps(doc, separators=(",", ":"), allow_nan=False) + ";\n")
    for file in ("index.html", "portal.js", "portal.css", "guide.js", "guide.css"):
        shutil.copyfile(HERE / "site" / file, out / file)
    shutil.copytree(HERE / "clauses", out / "clauses", dirs_exist_ok=True)
    shutil.copyfile(HERE / "inputs.json", out / "inputs.json")
    shutil.copyfile(HERE / "signals.json", out / "signals.json")
    for slug in GUIDES:
        shutil.copyfile(HERE/"language"/(slug+".yaml"), out/"clauses"/(slug+".yaml"))
    bundle(out / "practice-kit.zip")
    languages = sum(len(r.get("guide", {}).get("roots", {})) for r in doc["projects"])
    print(f"Verified {len(doc['projects'])} projects × {len(LIBRARY)} and {languages} language entries × 2")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--previous", type=Path)
    args = parser.parse_args()
    build(args.out.resolve(), args.previous)
