"""Build the library and reproducible kit from the same organization policy and portable clauses."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

import yaml
from check import HERE, LIBRARY, REF, decision, repository, verify_rules, workflow

ROOT = HERE.parents[2]


def local_portal():
    # Reuse the workspace transport and the actual federal checks. No remote connector.
    base = yaml.safe_load((ROOT / "examples/repo-portal-starter/seikika.yaml").read_bytes())
    connector, = base["connectors"]
    connector.update(config=dict(root=".", crates=False, repo=True), records=["repo"],
                     refresh=dict(repo=["external_ids"]), freshness=dict(repo="5m"))
    kind = next(k for k in base["kinds"] if k["name"] == "Repository")
    kind["fields"]["readmeEntrypoint"] = dict(type="boolean")
    kind["map"][0]["set"] = "{" + ", ".join(f"'{f}': record.{f}" for f in kind["fields"]) + "}"
    cards = yaml.safe_load((HERE.parent / "standards.yaml").read_bytes())["scorecards"]
    card = next(c for c in cards if c["name"] == "repo-hygiene")
    if card.pop("appliesTo") != "entity.scanned":
        raise ValueError("review local applicability")
    bound = [rule for k, v in LIBRARY.items() if k != "workflows" for rule in v["facts"].values()]
    if sorted(bound) != sorted(rule["name"] for rule in card["rules"]):
        raise ValueError("unmapped or duplicate repository rule")
    return yaml.safe_dump({"apiVersion": base["apiVersion"], "portal": base["portal"],
                           "connectors": [connector], "kinds": [kind], "scorecards": [card]}, sort_keys=False)


def pages():
    result = {}
    for slug, info in LIBRARY.items():
        raw = (HERE / (slug + ".yaml")).read_bytes()
        clause = REF["load_clause"](raw)
        if clause["id"] != f"https://seikika.com/practices/{slug}" or set(clause["require"]) != set(info["facts"]):
            raise ValueError(f"{slug}: broken clause binding")
        if set(info["examples"]) != {"pass", "fail", "unknown"}:
            raise ValueError(f"{slug}: incomplete examples")
        for expected, (_, facts) in info["examples"].items():
            if decision(slug, facts)["status"] != expected:
                raise ValueError(f"{slug}: incorrect example {expected}")
        result[slug] = dict(**info, clause=clause, raw=raw.decode(), edition=sha256(raw).hexdigest())
    return result


def project(data):
    verify_rules(data)
    portfolio = yaml.safe_load((HERE / "portfolio.yaml").read_bytes())
    results = {}
    for key in data["catalog"]["Repository"]:
        fields = data["entities"][key]["fields"]
        if fields["visibility"] != "public":
            raise ValueError("expected a public repository")
        member = portfolio["projects"].get(fields.get("githubId"))
        role, state = member[1:] if member and key == "repository:seikika/" + member[0] else ("Unclassified", "Unknown")
        score = data["scores"]["repo-hygiene"].get(key, {})
        if not fields.get("commit") or fields.get("scanned") is not True or fields.get("scanError"):
            score = {}
        results[key] = dict(role=role, state=state, practices=repository(score))
    for key in data["catalog"].get("Workflow", []):
        record = data["entities"][key]["fields"]
        if record["visibility"] != "public":
            raise ValueError("expected a public workflow")
        results[key] = workflow(record)
    return dict(reviewed=str(portfolio["reviewed"]), results=results)


def build(out):
    library = pages()
    public = {}
    if source := os.getenv("SEIKIKA_ORG_REPORT_DATA"):
        raw = Path(source).read_bytes()
        public = dict(digest=sha256(raw).hexdigest(), **project(json.loads(raw)))
    (out / "practices.json").write_text(json.dumps(dict(library=library, public=public)))
    files = {name: (HERE / name).read_bytes() for name in
             ["check.py", "library.yaml", "README.md", *(k + ".yaml" for k in LIBRARY)]}
    for name in ["reference.py", "requirements.txt", "LICENSE"]:
        files[name] = (ROOT / "openclausespec" / name).read_bytes()
    files["portal/seikika.yaml"] = local_portal().encode()
    with ZipFile(out / "kit.zip", "w") as archive:
        for name, body in files.items():
            archive.writestr(ZipInfo(name), body, compress_type=ZIP_DEFLATED)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
