"""Optional online collection. Only aggregate GitHub counts and public project facts leave the adapter."""
import argparse
import golang
from datetime import date, timedelta
import json
from pathlib import Path
import re
import subprocess
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen


def periods(end):
    """Four complete, disjoint 90-day UTC windows ending before the observation date."""
    return [(str(end - timedelta(days=i * 90)), str(end - timedelta(days=(i - 1) * 90 + 1)))
            for i in range(4, 0, -1)]


def history(rows, end, cache):
    windows = periods(end)
    wanted = [r for r in rows if r.get("sha")]
    for i in range(0, len(wanted), 5):
        batch = wanted[i:i + 5]
        query = []
        for j, r in enumerate(batch):
            owner, name = r["repo"].split("/")
            sha = r["sha"]
            if not all(re.fullmatch(r"[A-Za-z0-9._-]+", s) for s in (owner, name)) or not re.fullmatch("[a-f0-9]{40}", sha):
                raise ValueError("Invalid GitHub reference")
            if type(r["id"]) is not int or r["id"] < 1:
                raise ValueError("Expected a numeric GitHub database ID")
            dest = cache / str(r["id"])
            if dest.is_file():
                prior = json.loads(dest.read_text())
                if prior.get("sha") == sha and prior.get("end") == str(end):
                    continue
            counts = " ".join(f'w{k}:history(since:"{a}T00:00:00Z",until:"{b}T23:59:59Z"){{totalCount}}'
                              for k, (a, b) in enumerate(windows))
            query.append(f'r{j}:repository(owner:"{owner}",name:"{name}")'
                         f'{{isPrivate databaseId object(oid:"{sha}"){{... on Commit{{oid {counts}}}}}}}')
        if not query:
            continue
        cmd = ["gh", "api", "--hostname", "github.com", "graphql", "-f", "query=query{" + " ".join(query) + "}"]
        output = subprocess.run(cmd, capture_output=True, timeout=120, check=True)
        doc = json.loads(output.stdout)
        if doc.get("errors"):
            raise RuntimeError(f"GitHub history batch {i} returned errors")
        for j, r in enumerate(batch):
            response = (doc.get("data") or {}).get(f"r{j}") or {}
            obj = response.get("object") or {}
            if (response.get("isPrivate") is not False or response.get("databaseId") != r["id"]
                    or obj.get("oid") != r["sha"]):
                continue
            values = [(obj.get(f"w{k}") or {}).get("totalCount") for k in range(4)]
            if all(type(n) is int and n >= 0 for n in values):
                (cache / str(r["id"])).write_text(json.dumps({"sha": r["sha"], "end": str(end), "counts": values}))
        print("GitHub history", i, flush=True)
        time.sleep(0.7)


# Slugs that differ between the Landscape and the Insights directory.
ALIAS = {"gVisor": "google-gvisor", "Hive Commons": "hive-commons",
         "Open Workflow Specification": "serverlessworkflow", "VMAPI": "vm-api", "Curvine": "curvineio"}
SCORES = ("healthScoreV2 healthMaxScore healthLabel lifecycleLabel maintainerHealthScoreV2 "
          "securitySupplyChainScoreV2 developmentActivityScoreV2").split()
SIGNALS = ("busFactorCount orgCount medianIssueResponseS medianPrResponseS scorecardScore "
           "commitsLast6m closed12m opened12m merged12m closedUnmerged12m").split()


def repo_slug(url):
    return re.sub(r"^https?://(www\.)?github\.com/", "", url.lower().strip("/")).removesuffix(".git")


def insights(html, slug, primary):
    """Read indexed Nuxt JSON as data. Require both project and repository identity."""
    match = re.search(r'id="__NUXT_DATA__"[^>]*>(.*?)</script>', html, re.S)
    if not match:
        return None
    doc = json.loads(match[1])

    def find(keys):
        for item in doc:
            if isinstance(item, dict) and keys <= item.keys():
                return {k: doc[v] if v >= 0 else None for k, v in item.items()}
        return {}

    about = find({"repositories", "slug", "name", "archivedRepositories"})
    if about.get("slug") != slug:
        return None
    repos = sorted({repo_slug(doc[doc[num]["url"]]) for num in about["repositories"]})
    if primary.lower() not in repos:
        return None
    omitted = {k: sorted({repo_slug(doc[num]) for num in about.get(k+"Repositories") or []})
               for k in ("archived", "excluded", "unavailable")}
    scores = find({"maintainerHealthScoreV2", "healthScoreV2", "coveredCategoryCount"})
    signals = find({"busFactorScore", "responsivenessScore", "slug"})
    if signals.get("slug") != slug:
        signals = {}
    return dict(slug=slug, repos=repos, **omitted,
                scores={k: scores[k] for k in SCORES if k in scores},
                signals={k: signals[k] for k in SIGNALS if k in signals})


def scorecard(doc, primary):
    if doc["repo"]["name"].lower() != "github.com/" + primary.lower():
        return None
    return dict(commit=doc["repo"]["commit"], date=doc["date"], version=doc["scorecard"]["version"],
                score=doc["score"], checks={x["name"]: x["score"] if x["score"] >= 0 else None for x in doc["checks"]})


def enrich(rows, end, cache):
    """Import from a dated cache. A missing or mismatched observation never becomes a zero."""
    scans = {}
    for path in sorted((cache / "ossf").glob("*")):
        if path.suffix == ".part":
            continue
        doc = json.loads(path.read_text())
        key = doc["repo"]["name"].lower().removeprefix("github.com/")
        scans[key] = scorecard(doc, key)
    projects = []
    for raw in rows:
        row = {k: v for k, v in raw.items() if k not in ("lfx", "card", "history")}
        primary = row.get("repo", "")
        if primary:
            hist = cache / "history" / str(row["id"])
            if hist.is_file():
                doc = json.loads(hist.read_text())
                if doc["sha"] == row["sha"] and doc["end"] == str(end):
                    row["history"] = doc["counts"]
            slug = ALIAS.get(row["name"], row.get("lfx_slug"))
            if slug and re.fullmatch(r"[\w.-]+", slug):
                path = cache / "lfx-pages" / slug
                if path.is_file():
                    facts = insights(path.read_text(), slug, primary)
                    if facts:
                        row["lfx"] = facts
            if primary.lower() in scans:
                row["card"] = scans[primary.lower()]
        projects.append(row)
    golang.attach(projects, cache / "go")
    return dict(observed=str(end), windows=periods(end), projects=projects)


def download(url, dest):
    if dest.is_file():
        return True
    request = Request(url, headers={"User-Agent": "Seikika-CNCF-study/0.1 (+https://github.com/seikika/seikika)"})
    try:
        with urlopen(request, timeout=40) as response:
            body = response.read(12_000_001)
            if len(body) > 12_000_000:
                raise ValueError("Oversize response")
            dest.write_bytes(body)
    except HTTPError as exc:
        if exc.code in (401, 403, 429) or exc.code >= 500:
            print(f"Stopping {dest.parent.name} collection on HTTP {exc.code}. Uncollected results stay unknown.")
            return False
        if exc.code not in (404, 410):
            raise
    time.sleep(1)
    return True


def main():
    parser = argparse.ArgumentParser(description="Enrich a dated public inventory with historical and external data")
    parser.add_argument("inventory", type=Path)
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--fetch", action="store_true", help="Use gh and public APIs on the observation date")
    args = parser.parse_args()
    doc = json.loads(args.inventory.read_text())
    end = date.fromisoformat(doc["observed"])
    if args.fetch:
        if end != date.today():
            parser.error("Use a fresh inventory and empty cache for a new observation")
        args.cache.mkdir(parents=True, exist_ok=False)
        for sub in ("history", "lfx-pages", "ossf"):
            (args.cache / sub).mkdir()
        history(doc["projects"], end, args.cache / "history")
        golang.collect(doc["projects"], args.cache / "go")
        fetch_lfx = fetch_card = True
        for row in doc["projects"]:
            if not row.get("sha"):
                continue
            slug = ALIAS.get(row["name"], row.get("lfx_slug"))
            if fetch_lfx and slug and re.fullmatch(r"[\w-]+", slug):
                fetch_lfx = download("https://insights.linuxfoundation.org/project/" + slug, args.cache / "lfx-pages" / slug)
            if fetch_card:
                fetch_card = download("https://api.scorecard.dev/projects/github.com/" + row["repo"],
                                      args.cache / "ossf" / str(row["id"]))
    result = enrich(doc["projects"], end, args.cache)
    for field in ("history", "goScanned", "lfx", "card"):
        print(field, sum(field in r for r in result["projects"]), "of", len(result["projects"]))
    write(args.output, result)


def write(path, doc):
    lines = [json.dumps(r, separators=(",", ":"), ensure_ascii=False) for r in doc["projects"]]
    header = json.dumps({"observed": doc["observed"], "windows": doc["windows"]})
    path.write_text(header[:-1] + ', "projects": [\n' + ",\n".join(lines) + "\n]}\n")


if __name__ == "__main__":
    main()
