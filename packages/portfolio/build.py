"""Compile the standalone study from a native Seikika publication and the source evidence."""
import argparse
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from assemble import bundle

from practices.collectors.collect import periods
from emit import (CLAUSES, GUIDES, HERE, LIBRARY, REF, attach, decide, identity, language_facts, language_records,
                  measure, record)
import timeline
import federate


def project_rows(doc, report):
    rows = doc["projects"]
    when = doc["observed"]
    if doc["windows"] != [list(x) for x in periods(date.fromisoformat(when))]:
        raise ValueError("Wrong observation windows")
    if sum(k.startswith("census-project:") for k in report["entities"]) != len(rows) or len({identity(r) for r in rows}) != len(rows):
        raise ValueError("Unexpected project population")
    language_count = sum(len(r.get("guide", {}).get("roots", {})) for r in rows)
    sources = report.get("children", [])
    children = {c["key"]: c["report"] for c in sources if c.get("report") and not c.get("error")}
    if len(children) != len(sources) or children.keys() != federate.inventory(doc).keys():
        raise ValueError("Missing or duplicate repository publication")
    if sum(len(c["catalog"].get("ProjectLanguage", [])) for c in children.values()) != language_count:
        raise ValueError("Unexpected language population")
    for name, child in children.items():
        only, = child["catalog"]["Repository"]
        if child["entities"][only]["fields"]["title"] != name:
            raise ValueError("Repository source mismatch")
    for r in rows:
        child = children.get((r.get("repo") or "").lower())
        if child:
            verify_language(r, child)
        key = "census-project:" + identity(r)
        expected = record(r, when)["data"]
        native = report["entities"][key]["fields"]
        repository = "repository:" + identity(r)
        if child:
            fields = child["entities"][repository]["fields"]
            if fields["revision"] != r["sha"]:
                raise ValueError("Wrong revision")
            native = {**native, **{f: fields[f] for f in federate.REPO_FIELDS}}
        if any(native.get(k) != v for k, v in expected.items()
               if k != "id" and (child or k not in federate.REPO_FIELDS)):
            raise ValueError("Source mismatch for " + key)
        if "lfx" in r and r["repo"].lower() not in r["lfx"]["repos"]:
            raise ValueError("Wrong Insights project")
        if "history" in r and (len(r["history"]) != 4 or not all(type(n) is int and n >= 0 for n in r["history"])):
            raise ValueError("Invalid commit counts")
        results = {}
        for slug, clause in LIBRARY.items():
            owner, subject = (report, key) if slug.startswith("member-") else (child, repository)
            if not owner:
                results[slug] = "unknown"
                continue
            card = owner["scorecards"][slug]
            if (card["description"], card["rationale"]) != (clause["must"], clause["why"]):
                raise ValueError("Standards copy has drifted")
            status = owner["scores"][slug][subject]
            decision = "unknown" if status["level"] == "skipped" else status["rules"]["requirement"]
            if decision != native[next(iter(clause["require"]))]:
                raise ValueError("Decision drift for " + key + "/" + slug)
            results[slug] = decision
        yield dict(r, key=identity(r), results=results)


def verify_language(row, report):
    for slug, raw in GUIDES.items():
        card = report["scorecards"]["language-"+slug]
        clause = REF["load_clause"](raw)
        if (card["description"], card["rationale"]) != (clause["must"], clause["why"]):
            raise ValueError("Language clause copy has drifted")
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
        info.setdefault("support", {})[lang] = native["support"]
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


def build(out, previous=None):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / "inputs.json").read_bytes()
    doc = json.loads(source)
    doc["profile"] = json.loads((HERE/"portfolio.json").read_text())
    signals = (HERE/"signals.json").read_bytes()
    attach(doc, json.loads(signals))
    doc["signalDigest"] = sha256(signals).hexdigest()
    doc["languageClauses"] = {k: dict(REF["load_clause"](v), edition=sha256(v).hexdigest()) for k, v in GUIDES.items()}
    doc["failedSamples"] = [json.loads(f.read_text()) for f in sorted((HERE/"snapshots/failed").glob("*.json"))]
    doc["archive"] = timeline.history(doc, HERE / "snapshots")
    if previous:
        compare(doc, json.loads(previous.read_text()))
    home = out/"workspace"
    sources = federate.prepare(home, doc)
    subprocess.run(["seikika", "report", ".", "--skip", federate.SKIP, "-o", "web", "--out", str(out)], cwd=home, check=True)
    report = json.loads((out/"report.json").read_bytes())
    for child in report["children"]:
        raw = (home/sources[child["key"]]["path"]).read_bytes()
        if child.get("digest") != sha256(raw).hexdigest() or child.get("report") != json.loads(raw):
            raise ValueError("Unverified staged publication "+child["key"])
    doc["projects"] = list(project_rows(doc, report))
    doc.update(clauses=LIBRARY, digest=sha256(source).hexdigest())
    (out/"evidence.json").write_bytes(federate.encode(doc))
    (out/"clauses").mkdir()
    for slug, raw in CLAUSES.items():
        (out/"clauses"/(slug+".yaml")).write_bytes(raw)
    for slug in GUIDES:
        shutil.copyfile(HERE/"language"/(slug+".yaml"), out/"clauses"/(slug+".yaml"))
    bundle(out / "practice-kit.zip")
    languages = sum(len(r.get("guide", {}).get("roots", {})) for r in doc["projects"])
    print(f"Verified {len(sources)} publications, {len(doc['projects'])} projects and {languages} language entries")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--previous", type=Path)
    args = parser.parse_args()
    build(args.out.resolve(), args.previous)
