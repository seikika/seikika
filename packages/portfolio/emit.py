"""Project the same dated facts into Seikika and the public explorer."""
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy

import support
from practices.collectors.languages import CURRENT_ONLY

HERE = Path(__file__).resolve().parent
REF = runpy.run_path(str(HERE / "reference.py" if (HERE / "reference.py").exists()
                         else HERE.parents[1] / "openclausespec/reference.py"))
CLAUSES = {p.name.removesuffix(".ocs.yaml"): p.read_bytes() for p in sorted(HERE.glob("*/*.ocs.yaml"))}
LIBRARY = {k: dict(REF["load_clause"](v), edition=sha256(v).hexdigest()) for k, v in CLAUSES.items()}


def visible(n):
    return n > 0 if type(n) is int and n >= 0 else None


def every(values):
    if False in values:
        return False
    return True if values and all(values) else None


def measure(row, role=None):
    members = [m for m in row["clo"] if m[4] is False and (role is None or m[5] == role)]
    branch, contexts = [], []
    for _, commit, protected, count, _, _ in members:
        known = re.fullmatch("[a-f0-9]{40}", commit or "")
        branch.append(protected if known and type(protected) is bool else None)
        contexts.append(visible(count) if known else None)
    facts = dict(membersProtected=every(branch), membersChecked=every(contexts))
    if row.get("id") and row.get("repo") and re.fullmatch("[a-f0-9]{40}", row.get("sha", "")):
        if go := row.get("go"):
            if go["root"] not in go["skipped"]:
                facts["goVersion"] = bool(go["version"])
            if "test" in go["paths"]:
                facts["goTests"] = True
            if set(go["paths"]) & {"vet", "static", "lint"}:
                facts["goAnalysis"] = True
        files = row.get("security")
        facts.update(protectedBranch=row.get("protected"), visibleChecks=visible(row.get("contexts")),
                     securityFile=bool(files) if isinstance(files, list) else None)
    return {k: v for k, v in facts.items() if type(v) is bool}


def decide(facts):
    encoded = json.dumps(facts).encode()
    return {next(iter(LIBRARY[k]["require"])): REF["evaluate"](raw, encoded) for k, raw in CLAUSES.items()}


def identity(row):
    return "gh-" + str(row["id"]) if row.get("id") else "project-" + row["name"].lower()


def record(row, when):
    primary = row.get("repo")
    health = row.get("lfx", {}).get("scores", {})
    score = health.get("healthScoreV2")
    data = dict(id=identity(row), title=row["name"], stage=row["stage"], observation=when,
                primary=primary or "unresolved", revision=row.get("sha", "unknown"),
                proof=f"https://github.com/{primary}/tree/{row['sha']}" if primary else "No public primary head",
                lfx=row.get("lfx", {}).get("slug", "unverified"),
                externalHealth=f"{score}/{health.get('healthMaxScore')}" if score is not None else "unknown",
                activity=json.dumps(row.get("history", "unknown")),
                scorecard=str(row.get("card", {}).get("score", "unknown")),
                members=", ".join(x[0] for x in row["clo"] if x[4] is False) or "unresolved",
                **decide(measure(row)))
    return dict(type="record", kind="project", externalId="project:" + data["id"], data=data)




GUIDES = {name: (HERE / "language" / (name+".yaml")).read_bytes() for name in ("testing", "analysis")}
HANDBOOK = json.loads((HERE/"language/guide.json").read_text())
LANGUAGES = {"go": "Go", "rust": "Rust", "js": "JavaScript", "python": "Python"}


def attach(doc, signals):
    from practices.collectors.observe import dates
    if doc["observed"] != signals["observed"] or signals["cutoffs"] != dates(doc["observed"]):
        raise ValueError("Source observations cover different periods")
    expected = {str(r["id"]) for r in doc["projects"] if r.get("sha")}
    if expected != set(signals["projects"]):
        raise ValueError("Inconsistent project sets")
    for r in doc["projects"]:
        if r.get("sha"):
            info = signals["projects"][str(r["id"])]
            if "reviews" in info or info["sha"] != r["sha"] or len(info["past"]) != len(signals["cutoffs"]):
                raise ValueError("Unexpected source revision or missing observations")
            info["dates"] = signals["cutoffs"]
            r["guide"] = info
    doc["cutoffs"] = signals["cutoffs"]
    support.bind(doc, HERE/"reviews.json", {k: sha256(v).hexdigest() for k, v in GUIDES.items()})


def language_facts(info, lang, direct=False):
    result = {}
    for practice, name in (("testing", "test"), ("analysis", "analysis")):
        paths = [info["found"].get(k) for k in support.signals(lang, practice)]
        trace = min((p for p in paths if p and (not direct or (len(p) == 1 and p[0] not in CURRENT_ONLY))), key=len, default=[])
        field = name+"Entry"
        clause = GUIDES[practice]
        facts = {field: True} if trace else {}
        result[field] = REF["evaluate"](clause, json.dumps(facts).encode())
        result[name+"Trace"] = " / ".join(trace) or "unobserved"
    return result


def language_records(row):
    info = row.get("guide", {})
    for lang, marker in info.get("roots", {}).items():
        key = identity(row) + "-" + lang
        levels = {k: support.summarize(info, lang, k) for k in GUIDES}
        past = []
        for date, state in zip(info.get("dates", []), info["past"]):
            if state and lang in state["roots"]:
                facts = language_facts(state, lang, direct=True)
                past.append(f"{date} · tests {facts['testEntry']} · analysis {facts['analysisEntry']} · {state['sha']}")
        notes, tools = [], []
        for category, (tool, _, why, url) in HANDBOOK["practices"][lang].items():
            trace = info["found"].get(lang+"."+category)
            if trace:
                tools.append(tool)
                notes.append(f"{tool} · {why} {' → '.join(trace)} · {url}")
        support_text = [k+" · "+", ".join(f"{name} {v}" for name, v in values.items() if name != "steps")
                        for k, values in levels.items()]
        for practice, reviews in info.get("reviews", {}).get(lang, {}).items():
            for level, item in sorted(reviews.items()):
                support_text.extend([f"{practice} · {level} · {item['reviewer']} · {item['date']} · {item['basis']}",
                                     item["url"]])
        data = dict(id=key, history=past, support=support_text, tools=tools, guide=notes,
                    sourceUrl=f"https://github.com/{row['repo']}/tree/{row['sha']}", title=row["name"] + " · " + LANGUAGES[lang], primary=row["repo"],
                    language=lang, revision=row["sha"], manifest=marker, **language_facts(info, lang))
        yield dict(type="record", kind="language", externalId="language:" + key, data=data)
