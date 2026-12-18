"""Prepare independent, replayable repository portals. Seikika owns composition."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import json
import re
import subprocess

import yaml
from practices.collectors import external
from emit import HERE, identity, language_records, record

# The portfolio has only workspace data. Avoid starting the CLI's implicit
# self-inspection and assessment adapters in every producer checkout.
SKIP = "seikika,seikika-assessments,seikika-languages"
PACKAGES = ("practices", "go", "language", "scope")
MEMBER_FIELDS = ("protectedBranch", "visibleChecks")
REPO_FIELDS = (*MEMBER_FIELDS, "securityFile", "goVersion", "goTests", "goAnalysis")


def inventory(doc):
    """Multiple projects can share a member. Never silently join inconsistent revisions."""
    repos = {}
    for p in doc["projects"]:
        entries = list(p["clo"])
        if p.get("repo"):
            entries.append([p["repo"], p["sha"], p.get("protected"), p.get("contexts"), p.get("archived"), "primary"])
        for name, sha, protected, count, archived, role in entries:
            key = name.lower()
            if not re.fullmatch(r"[a-z0-9-]+/[a-z0-9_.-]+", key) or key.split("/")[1] in (".", ".."):
                raise ValueError("Invalid repository identity")
            facts = (sha, protected, count, archived)
            item = repos.setdefault(key, dict(facts=facts, projects=set()))
            if item["facts"] != facts:
                raise ValueError("Conflicting observations for "+key)
            item["projects"].add(p["name"])
            if role == "primary" and key == (p.get("repo") or "").lower():
                if "primary" in item and item["primary"] is not p:
                    raise ValueError("Duplicate primary "+key)
                item["primary"] = p
    return repos


def observation(key, item, when):
    sha, protected, count, archived = item["facts"]
    primary = item.get("primary")
    source = primary or dict(repo=key, name=key, id=key, stage="member", sha=sha or "",
                             protected=protected, contexts=count, clo=[])
    data = record(source, when)["data"]
    return dict(id=identity(primary) if primary else key, title=key, sourceUrl=data["proof"], project=", ".join(sorted(item["projects"])),
                coverage=("Primary" if primary else "Member only")+(" · archived" if archived else ""),
                **{k: data[k] for k in ("stage", "observation", "revision", "proof", *REPO_FIELDS)})


def encode(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True, allow_nan=False).encode()


def publish(folder):
    """Only export the public catalog. Avoid repeating the CLI schema for every source."""
    raw = subprocess.check_output(["seikika", "report", "--tree", "--skip", SKIP, "-o", "snapshot", "."], cwd=folder)
    report = json.loads(raw)
    kinds = {"Repository", "ProjectLanguage"}
    for table in ("catalog", "kinds"):
        report[table] = {k: v for k, v in report[table].items() if k in kinds}
    ids = {i for group in report["catalog"].values() for i in group}
    for table in ("entities", "entityOverview", "views"):
        report[table] = {k: v for k, v in report[table].items() if k in ids}
    report["pageTemplates"] = {}
    report.pop("actions", None)  # Offline readers intentionally remove executable actions.
    return report


def external_path(key):
    return Path("repositories")/("repo-"+sha256(key.encode()).hexdigest()[:24])/"report.json"


def subject(report):
    only, = report["catalog"]["Repository"]
    if not re.fullmatch(r"repository:gh-[1-9][0-9]*", only):
        raise ValueError("Adoption requires a primary with a stable GitHub ID")
    return only.split(":")[1]


def activate(profile, workspace, sources):
    """The operator approves a content-addressed snapshot by committing it.
    Preserve the external publication separately for comparison and rollback.
    Never import producer manifest code or execute an incoming connector.
    """
    seen = set()
    for path in sorted((profile/"adoptions").glob("*")):
        raw = path.read_bytes()
        if path.name != sha256(raw).hexdigest()+".json":
            raise ValueError("Adoption filename must pin the reviewed SHA-256")
        report = json.loads(raw)
        key = report["portal"]
        if key not in sources or key in seen:
            raise ValueError("Unknown or duplicate adoption")
        seen.add(key)
        source = sources[key]
        prior = (workspace/source["path"]).read_bytes()
        expected = json.loads(prior)
        publisher = "maintained-"+subject(expected)
        expected["portalName"] = expected["publication"]["portal"] = publisher
        only, = expected["catalog"]["Repository"]
        owner = report["views"][only]["owner"]["owner"]
        if not re.fullmatch(r"group:[a-z0-9][a-z0-9._-]*", owner):
            raise ValueError("Expected a repository owner group")
        for view in expected["views"].values():
            view["owner"]["owner"] = owner
        # Check canonical bytes, including evidence, editions, scope and outcomes.
        # Equal score levels alone do not establish an equivalent publication.
        if raw != encode(expected):
            raise ValueError("Repository publication differs from the reviewed contract for "+key)
        dest = workspace/"adoptions"/path.name
        dest.parent.mkdir(exist_ok=True)
        dest.write_bytes(raw)
        sources[key] = dict(title=key+" · repository publication · "+owner, public=True,
                            path=dest.relative_to(workspace).as_posix())


def prepare(home, doc):
    home.mkdir(parents=True)
    for name in PACKAGES:
        subprocess.run(["seikika", "vendor", str(HERE/name), "--portal", str(home)],
                       check=True, stdout=subprocess.DEVNULL)
    repos = inventory(doc)
    additions = external.bind(HERE, doc["projects"])
    when = doc["observed"]

    def leaf(key):
        item = repos[key]
        row = observation(key, item, when)
        artifact = home/external_path(key)
        folder = artifact.parent
        folder.mkdir(parents=True)
        packages = ["public-practice"]
        languages = [entry["data"] for entry in language_records(item.get("primary", {}))]
        if "primary" in item:
            packages += ["go-practices", "language-practices"]
        manifest = dict(apiVersion="seikika.com/v1alpha1",
                        portal=dict(name=folder.name, title=key, owner="group:maintainers", seikika="0.12"),
                        include=[{"package": "../../packages/"+p, "with": {}} for p in packages])
        cards, evidence = additions.get(key, ([], dict(signals=[], citations=[], fileDigest="unmeasured")))
        if cards:
            manifest["scorecards"] = cards
        row.update(evidence)
        (folder/"seikika.yaml").write_text(yaml.safe_dump(manifest, sort_keys=False))
        (folder/"repository.json").write_bytes(encode([row]))
        (folder/"language.json").write_bytes(encode(languages))
        report = publish(folder)
        actual = report["entities"]["repository:"+row["id"]]["fields"]
        if actual != {k: v for k, v in row.items() if k != "id"}:
            raise ValueError("Repository observation mismatch for "+key)
        artifact.write_bytes(encode(report))
        return key, dict(title=key+" · external observation", path=artifact.relative_to(home).as_posix(), public=True)

    with ThreadPoolExecutor(max_workers=4) as pool:
        sources = dict(pool.map(leaf, sorted(repos)))
    activate(HERE, home, sources)
    manifest = yaml.safe_load((HERE/".seikika/seikika.yaml").read_text())
    manifest["portal"]["title"] += " · external observations · " + when
    manifest["federation"] = {"reportSources": sources}
    (home/"seikika.yaml").write_text(yaml.safe_dump(manifest, sort_keys=False))
    # The parent derives its policy inputs from the staged repository observations.
    # Compare those inputs with the independent snapshot in build.project_rows.
    observations = {}
    for key, source in sources.items():
        child = json.loads((home/source["path"]).read_bytes())
        only, = child["catalog"]["Repository"]
        observations[key] = child["entities"][only]["fields"]
    projects = []
    for p in doc["projects"]:
        fields = record(p, when)["data"]
        active = [observations[m[0].lower()] for m in p["clo"] if m[4] is False]
        for target, field in zip(("membersProtected", "membersChecked"), MEMBER_FIELDS):
            levels = {row[field] for row in active}
            fields[target] = "fail" if "fail" in levels else "pass" if levels == {"pass"} else "unknown"
        projects.append({k: v for k, v in fields.items() if k not in REPO_FIELDS})
    (home/"project.json").write_bytes(encode(projects))
    return sources
