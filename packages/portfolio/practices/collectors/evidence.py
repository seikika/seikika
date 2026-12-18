"""Bind public CI steps to a repository and revision, without retrieving job logs."""
import json
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import re
import argparse
import time

from .observe import query


def collect(rows, dest):
    dest.mkdir(parents=True, exist_ok=True)
    todo = [r for r in rows if r.get("sha") and not (dest / r["sha"]).exists()]
    def fetch(r):
        owner, name = r["repo"].split("/")
        if not re.fullmatch(r"[\w.-]+/[\w.-]+", r["repo"]) or not re.fullmatch("[a-f0-9]{40}", r["sha"]):
            raise ValueError("Invalid reference")
        source = query(f'repository(owner:"{owner}",name:"{name}"){{databaseId isPrivate '
                       f'head:object(oid:"{r["sha"]}"){{oid ... on Commit{{statusCheckRollup{{'
                       'contexts(first:40){totalCount nodes{... on CheckRun{detailsUrl conclusion '
                       'steps(first:40){totalCount nodes{number name conclusion status}}}}}}}}}')["repository"]
        step_results(r, source)
        (dest / r["sha"]).write_text(json.dumps(source))
        time.sleep(0.6)

    with ThreadPoolExecutor(max_workers=2) as pool:
        for start in range(0, len(todo), 4):
            list(pool.map(fetch, todo[start:start+4]))
            print("CI steps", start+len(todo[start:start+4]), flush=True)


def linked(rows, cache, day):
    from .observe import blob_queries
    from .languages import current, inspect
    path = cache / "links"
    path.mkdir(exist_ok=True)
    for depth in range(3):
        todo = []
        for r in rows:
            if "sha" not in r:
                continue
            sha = r["sha"]
            dest = path / sha
            if dest.exists() and json.loads(dest.read_text())["depth"] >= depth:
                continue
            sources = [cache / "go" / sha, cache / "multi" / (sha + "-" + day)]
            files = current(*(json.loads(p.read_text()) for p in sources))
            children = json.loads(dest.read_text())["blobs"] if dest.exists() else {}
            _, refs = inspect(files, children)
            if not refs or len(children) >= 32:
                dest.write_text(json.dumps(dict(depth=3, blobs=children, capped=bool(refs))))
                continue
            todo.append((r, refs[:32-len(children)], children, dest))
        for start in range(0, len(todo), 4):
            group = todo[start:start+4]
            terms = []
            for j, (r, refs, _, _) in enumerate(group):
                owner, name = map(json.dumps, r["repo"].split("/"))
                if not re.fullmatch("[a-f0-9]{40}", r["sha"]):
                    raise ValueError("Invalid SHA")
                terms.append(f'r{j}:repository(owner:{owner},name:{name}){{databaseId isPrivate '
                             + blob_queries(r["sha"], refs) + "}")
            data = query(" ".join(terms))
            for j, (r, refs, children, dest) in enumerate(group):
                obj = data[f"r{j}"]
                if obj["databaseId"] != r["id"] or obj["isPrivate"] is not False:
                    raise ValueError("Unverified source")
                children.update({p: obj["b"+str(i)] for i, p in enumerate(refs)})
                dest.write_text(json.dumps(dict(depth=depth, blobs=children, capped=False)))
            print("References", depth, start+len(group), "of", len(todo), flush=True)
            time.sleep(0.6)


def step_results(row, raw):
    """Keep only narrow command labels, never log lines or arbitrary step names."""
    from .languages import invocation
    if raw["isPrivate"] is not False or raw["databaseId"] != row["id"] or raw["head"]["oid"] != row["sha"]:
        raise ValueError("Unverified CI source")
    ctx = (raw["head"].get("statusCheckRollup") or {}).get("contexts", {})
    found, truncated = [], ctx.get("totalCount", 0) > len(ctx.get("nodes", []))
    for job in ctx.get("nodes", []):
        url = job.get("detailsUrl") or ""
        if not re.fullmatch("https://github[.]com/" + re.escape(row["repo"]) + r"/actions/runs/\d+/job/\d+", url, re.I):
            continue
        steps = job["steps"]
        truncated |= steps["totalCount"] > len(steps["nodes"])
        for s in steps["nodes"]:
            # A matching name is evidence of a reported step, never proof of the commands run.
            name = s["name"].removeprefix("Run ")
            keys = invocation(name)
            if re.fullmatch(r"(?:make )?(?:(?:unit|integration) )?tests?", name, re.I):
                keys.add("general.test")
            if re.fullmatch(r"(?:make )?lint", name, re.I):
                keys.add("general.lint")
            if re.fullmatch(r"golangci(?:-lint|/golangci-lint-action@[^ ]+)", name, re.I):
                keys.add("go.lint")
            for key in sorted(keys):
                found.append([key, s["conclusion"] or s["status"], job["conclusion"] or "PENDING", url, s["number"]])
    return dict(steps=found, truncated=truncated)


def project(row, cache, day):
    from .languages import current, files_for, inspect
    from .observe import HIST, dates
    sha = row["sha"]
    if not re.fullmatch("[a-f0-9]{40}", sha):
        raise ValueError("Bad revision")

    def read(folder, name):
        doc = json.loads((cache / folder / name).read_text())
        if doc.get("databaseId") != row["id"] or doc["isPrivate"] is not False:
            raise ValueError("Repository identity changed")
        return doc

    go = read("go", sha)
    extra = read("multi", sha+"-"+day)
    if go["head"]["oid"] != sha or extra["anchor"]["oid"] != sha:
        raise ValueError("Wrong source revision")
    refs = json.loads((cache / "links" / sha).read_text())
    data, missing = inspect(current(go, extra), refs["blobs"])
    data.update(sha=sha, limited=refs["capped"] or bool(missing),
                **step_results(row, read("steps", sha)))
    data["past"] = []
    for i, (cut, oid) in enumerate(zip(dates(day), extra["commits"], strict=True)):
        if not oid:
            data["past"].append(None)
            continue
        at = extra["anchor"][f"w{i}"]["nodes"][0]
        old = read("multi", oid)
        if old["anchor"]["oid"] != oid or at["oid"] != oid or at["committedDate"] > cut+"T00:00:00Z":
            raise ValueError("History join mismatch")
        state, _ = inspect(files_for(old, HIST))
        data["past"].append(dict(sha=oid, committed=at["committedDate"][:10], **state))
    return data


def export(doc, cache, dest):
    from .observe import dates
    day = doc["observed"]
    header = dict(observed=day, cutoffs=dates(day))
    rows = {}
    for r in doc["projects"]:
        if r.get("sha"):
            rows[r["id"]] = project(r, cache, day)
    body = ",\n".join(f'"{k}":' + json.dumps(v, separators=(",", ":")) for k, v in sorted(rows.items()))
    dest.write_text(json.dumps(header)[:-1] + ', "projects": {\n' + body + "\n}}\n")

if __name__ == "__main__":
    from . import observe
    parser = argparse.ArgumentParser(description="Collect and project language evidence for a dated census cache")
    parser.add_argument("input", type=Path)
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--fetch", action="store_true")
    args = parser.parse_args()
    doc = json.loads(args.input.read_text())
    if args.fetch:
        if doc["observed"] != time.strftime("%Y-%m-%d", time.gmtime()):
            parser.error("Use a current UTC inventory to query job status")
        observe.collect(doc["projects"], args.cache / "multi", doc["observed"])
        linked(doc["projects"], args.cache, doc["observed"])
        collect(doc["projects"], args.cache / "steps")
    export(doc, args.cache, args.output)
