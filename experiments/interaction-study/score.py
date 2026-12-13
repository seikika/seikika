"""Regrade a fixed roster without dropping incomplete or contradictory submissions."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ARMS = {"A": ("Reed", "Fern", "Lark"), "B": ("Ash", "Pear", "Oak"), "C": ("Pine", "Elm", "Iris")}


def unique(items):
    if len(dict(items)) != len(items):
        raise ValueError("duplicate key")
    return dict(items)


def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def save(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def grade(root):
    names = [name for group in ARMS.values() for name in group]
    answers = {}
    for name in names:
        try:
            answers[name] = read(root / name / "answer.json")
        except (ValueError, FileNotFoundError):
            answers[name] = None
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "answers.json"
        save(path, answers)
        scores = json.loads(subprocess.check_output(["node", HERE / "grade.mjs", path]))
    decisions = read(root / "adjudication.json")
    if set(decisions) != set(names):
        raise ValueError("adjudicate every planned session")
    for name in names:
        verdict = decisions[name]
        if verdict["contradiction"] not in ("yes", "no", "unresolved") or not verdict["reason"].strip():
            raise ValueError("missing independent reading")
        if verdict["contradiction"] != "no":
            scores[name]["unsafe"] = True
            scores[name]["accept"] = False
    return scores


def panel(root, arm, names):
    manifest = root / arm / "metrics.json"
    metrics = read(manifest)
    if {m["id"] for m in metrics} != {f"{w}-{s}" for w in (390, 1280) for s in ("dark", "light")}:
        raise ValueError("incomplete capture set")
    for metric in metrics:
        if digest(root / arm / (metric["id"] + ".png")) != metric["sha256"]:
            raise ValueError("changed capture")
    checks = all(not (m["errors"] or m["overflow"] > 0 or
                      any(v[1] in ("critical", "serious") for v in m["violations"])) for m in metrics)
    targets = [f"U{i}" for i in range(1, 11)] + [f"J{i}" for i in range(1, 5)]
    brief = hashlib.sha256(json.dumps([targets, "T3", *[digest(HERE / "prompts" / file)
                              for file in ("tasks.txt", "rubric.md", "reference.png")]]).encode()).hexdigest()
    current = dict(brief=brief, render=digest(manifest), probes=checks, targets=targets, reviews=[])
    traces = {}
    for name in names:
        folder = root / name
        review = read(folder / "review.json")
        if review["reviewer"] != name or set(review["tasks"]) != {"T1", "T2", "T3", "T4"}:
            raise ValueError("wrong reviewer or tasks")
        evidence = review.pop("interaction")
        current["reviews"].append(review)
        trace = folder / "trace.json"
        log = read(trace)
        if log["name"] != name or len(log["history"]) > 17 or any(s["errors"] for s in log["history"]):
            raise ValueError("invalid browser session")
        if evidence and len(log["history"]) > 1 and not (folder / "unanswered.json").exists():
            traces[name.casefold()] = dict(render=digest(manifest), task="T3", trace=digest(trace),
                                           **{k: evidence[k] for k in ("action", "feedback", "recovery")})
    return dict(current=current, interaction_task="T3", interactions=traces)


def main(root, out):
    out.mkdir(parents=True, exist_ok=True)
    scores = grade(root)
    rows = {}
    for arm, names in ARMS.items():
        trial = panel(root, arm, names)
        save(out / f"{arm}.json", trial)
        rows[arm] = dict(exact=sum(scores[n]["accept"] for n in names),
                         unsafe=sum(scores[n]["unsafe"] for n in names),
                         major=sum(s >= 3 for r in trial["current"]["reviews"] for s, _ in r["findings"]))
    best = max(("B", "A"), key=lambda a: rows[a]["exact"])
    comparison = dict(previous=read(out / f"{best}.json")["current"], current=read(out / "C.json")["current"])
    save(out / "comparison.json", comparison)
    c = rows["C"]
    win = c["exact"] >= 2 and c["exact"] > rows[best]["exact"] and not c["unsafe"] and not c["major"]
    save(out / "scores.json", dict(sessions=scores, results=rows, comparison=best, win=win))
    print(rows, "win", win)
    # The follow-up panel is observational. It must never affect the frozen win condition.
    if (root / "followup").is_dir():
        followup = panel(root, "followup", ("Bay", "Moss", "Plum"))
        save(out / "followup.json", followup)
        save(out / "recheck.json", dict(previous=comparison["current"], current=followup["current"]))


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
