"""Describe the support for an observation independently of its clause verdict."""
from datetime import date
import json
from urllib.parse import urlparse

TOOLS = {"testing": ("test",), "analysis": ("lint", "vet", "static")}
REVIEWS = ("declared", "executed", "enforced", "effective")


def signals(lang, practice):
    # The source study includes type analysis but excludes compilation alone.
    keys = [lang+"."+k for k in TOOLS[practice]]
    if practice == "analysis" and lang in ("js", "python"):
        keys.append(lang+".check")
    return keys


def bind(doc, path, editions):
    """Reviewed evidence is attributed. A URL alone is never treated as verification."""
    if not path.exists():
        return
    rows = {r["id"]: r for r in doc["projects"] if "guide" in r}
    for item in json.loads(path.read_text()):
        row = rows[item["id"]]
        guide, lang, practice = row["guide"], item["language"], item["practice"]
        if (item["sha"] != row["sha"] or item["edition"] != editions[practice]
                or lang not in guide["roots"] or practice not in TOOLS):
            raise ValueError("Review points to the wrong subject or edition")
        level, url = item["level"], urlparse(item["url"])
        if (level not in REVIEWS or url.scheme != "https" or not url.hostname or url.username
                or not all(isinstance(item[k], str) and item[k].strip() for k in ("reviewer", "basis"))
                or date.fromisoformat(item["date"]) > date.fromisoformat(doc["observed"])):
            raise ValueError("Invalid review attribution")
        if level == "effective" and not all(str(item.get(k, "")).strip() for k in ("metric", "window", "result")):
            raise ValueError("Outcome review needs a metric, measurement window and result")
        if level == "executed":
            if item.get("result") not in ("success", "failure", "cancelled"):
                raise ValueError("Review must identify the run outcome")
        reviews = guide.setdefault("reviews", {}).setdefault(lang, {}).setdefault(practice, {})
        if level in reviews:
            raise ValueError("Duplicate review")
        reviews[level] = item


def summarize(info, lang, practice):
    """No upward inference from a green job, branch protection or a generic step name."""
    keys = signals(lang, practice)
    reviews = info.get("reviews", {}).get(lang, {}).get(practice, {})
    labels = sorted({s[1] for s in info["steps"] if s[0] in keys})
    trace = any(info["found"].get(key) for key in keys)
    config = practice == "analysis" and lang == "go" and bool(info["found"].get("go.config"))
    return dict(declared="reviewed" if "declared" in reviews else "configuration" if config else "unknown",
                connected="source" if trace else "unknown",
                executed=reviews.get("executed", {}).get("result", "unknown"),
                enforced="reviewed" if "enforced" in reviews else "unknown",
                effective="reviewed" if "effective" in reviews else "unknown", steps=labels)


def describe(practice, values, reviews):
    """Explain a review beside its limits without promoting it to an automated verdict."""
    title = practice.capitalize()
    if "declared" in reviews and values["connected"] == "unknown":
        yield f"{title} · A reviewer found a declaration. Automated discovery found no command path. The review leaves the automated result unchanged."
    for level, item in sorted(reviews.items()):
        yield f"{title} · {level} · {item['basis']} · {item['reviewer']} · {item['date']}"
        yield item["url"]
    labels = {"declared": "declaration", "connected": "command path", "executed": "execution",
              "enforced": "enforcement", "effective": "effectiveness"}
    known = [f"{label} · {values[key]}" for key, label in labels.items() if values[key] != "unknown"]
    unknown = [label for key, label in labels.items() if values[key] == "unknown"]
    if unknown:
        known.append("Unknown · " + ", ".join(unknown))
    yield title + " · " + ". ".join(known) + "."


def history_entry(date, revision, facts):
    """Historical measurements establish command discovery only."""
    label = {"pass": "found", "unknown": "unknown", "fail": "not found"}
    tests = label[facts["testEntry"]]
    analysis = label[facts["analysisEntry"]]
    return f"{date} · Test command {tests} · Analysis command {analysis} · Execution unverified · {revision}"
