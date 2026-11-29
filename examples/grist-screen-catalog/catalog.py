"""Compile Git-owned catalog inputs and publish them to Grist."""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import sys
from pathlib import Path, PurePosixPath
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import Request, urlopen

import yaml

ROOT = Path(__file__).resolve().parent
CATALOG_PREFIX = "catalog.example.com/"
CATALOG_TYPES = {"screen", "ui-component"}
SLUG = re.compile(r"[a-z][a-z0-9-]*")
TABLES = {
    "Screens": {
        "Key": "Text", "Name": "Text", "Title": "Text", "Kind": "Text", "Owner": "Text",
        "Application": "Text", "Route": "Text", "Figma": "Text", "Screenshot": "Text",
        "Source": "Text", "Pageviews": "Int", "TrafficStatus": "Text", "TrafficWindow": "Text",
        "EvidenceRevision": "Text", "Current": "Bool",
    },
    "Assessments": {
        "Key": "Text", "Title": "Text", "Scope": "Text", "Question": "Text",
        "Version": "Text", "Current": "Bool",
    },
    "Reviews": {
        "ScreenTitle": "Text", "Assessment": "Text", "Verdict": "Choice", "Notes": "Text",
        "Current": "Bool", "Owner": "Text", "Question": "Text", "Evidence": "Text",
        "Key": "Text", "Screen": "Text", "Version": "Text",
    },
}


def request(url, *, headers=None, payload=None):
    headers = dict(headers or {})
    data = None
    if payload is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(payload).encode()
    request = Request(url, data=data)
    for name, value in headers.items():
        request.add_unredirected_header(name, value)
    try:
        with urlopen(request, timeout=30) as response:
            return json.load(response)
    except HTTPError as error:
        path = urlsplit(url).path
        raise ValueError(f"{error.code} {path}: {error.read(1000).decode(errors='replace')}") from error


def required_text(value, description):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{description} must be nonempty text")
    return value


def slug(value, description):
    if not isinstance(value, str) or not SLUG.fullmatch(value):
        raise ValueError(f"{description} must be a lowercase slug")
    return value


def revision(*values):
    return hashlib.sha256(json.dumps(values, sort_keys=True).encode()).hexdigest()[:12]


def gitlab_file(gitlab_url, project, path, ref):
    base = gitlab_url.rstrip("/")
    token = os.environ.get("GITLAB_READ_TOKEN")
    headers = {"PRIVATE-TOKEN": token} if token else {}
    query = urlencode({"ref": ref})
    return request(
        f"{base}/api/v4/projects/{quote(project, safe='')}/repository/files/{quote(str(path), safe='')}?{query}",
        headers=headers,
    )


def repository(local, project, ref, gitlab_url, group, verify_fixtures):
    fixture = local / "catalog-info.yaml"
    if not group:
        return fixture.read_text(), "", ""

    full_project = f"{group}/{project}"
    item = gitlab_file(gitlab_url, full_project, fixture.name, ref)
    commit = item["commit_id"]
    if not re.fullmatch(r"[0-9a-f]{40,64}", commit):
        raise ValueError(f"{project}: GitLab did not return a commit ID")
    source = base64.b64decode(item["content"], validate=True).decode()
    if verify_fixtures and source != fixture.read_text():
        raise ValueError(f"{project}@{commit} differs from the tested fixture copy")
    link = f"{gitlab_url.rstrip('/')}/{quote(full_project)}/-/blob/{commit}/"
    return source, link, commit


def load_screens(root, projects, gitlab_url, group, fixture_url, verify_fixtures):
    screens = {}
    for project, ref in sorted(projects.items()):
        slug(project, "project")
        local = root / "fixtures" / "repositories" / project
        source, link, commit = repository(
            local, project, required_text(ref, "Git ref"), gitlab_url, group, verify_fixtures
        )
        entities = {}
        for doc in yaml.safe_load_all(source):
            if not doc or doc.get("kind") != "Component":
                continue
            if doc.get("apiVersion") != "backstage.io/v1alpha1":
                raise ValueError(f"{project}: unexpected Component apiVersion")
            metadata, spec = doc["metadata"], doc["spec"]
            namespace = slug(metadata.get("namespace", "default"), "namespace")
            name = slug(metadata["name"], "component name")
            key = f"component:{namespace}/{name}"
            if key in entities or key in screens:
                raise ValueError(f"duplicate component {key}")
            entities[key] = doc

        for key, doc in entities.items():
            metadata, spec = doc["metadata"], doc["spec"]
            if spec["type"] not in CATALOG_TYPES:
                continue
            owner = required_text(spec["owner"], f"{key} owner")
            if not re.fullmatch(r"group:[a-z][a-z0-9-]*/[a-z][a-z0-9-]*", owner):
                raise ValueError(f"{key}: owner must be a fully qualified Backstage group reference")
            parent = spec.get("subcomponentOf")
            if parent not in entities or entities[parent]["spec"]["type"] != "website":
                raise ValueError(f"{key}: subcomponentOf must name a website in the same repo")
            annotations = metadata.get("annotations", {})
            route = annotations.get(CATALOG_PREFIX + "route", "")
            if spec["type"] == "screen" and (not isinstance(route, str) or not route.startswith("/")):
                raise ValueError(f"{key}: screen route must start with /")
            screenshot = PurePosixPath(required_text(
                annotations.get(CATALOG_PREFIX + "screenshot"), f"{key} screenshot"
            ))
            if screenshot.is_absolute() or ".." in screenshot.parts or screenshot.suffix != ".png":
                raise ValueError(f"{key}: screenshot must be a repo-relative PNG")
            if (not group or verify_fixtures) and not (local / screenshot).is_file():
                raise ValueError(f"{key}: missing screenshot {screenshot}")
            if group and verify_fixtures:
                remote = gitlab_file(gitlab_url, f"{group}/{project}", screenshot, commit)
                if base64.b64decode(remote["content"], validate=True) != (local / screenshot).read_bytes():
                    raise ValueError(f"{key}: screenshot {screenshot} differs from the tested fixture copy")
            links = [entry["url"] for entry in metadata.get("links", []) if entry.get("type") == "figma"]
            if len(links) != 1 or not links[0].startswith("https://www.figma.com/"):
                raise ValueError(f"{key}: expected one canonical Figma link")
            fixture = f"fixtures/repositories/{project}/"
            if fixture_url:
                fixture = f"{fixture_url.rstrip('/')}/{fixture}"
            screens[key] = {
                "Key": key, "Name": metadata["name"],
                "Title": required_text(metadata.get("title"), f"{key} title"),
                "Kind": spec["type"], "Owner": owner, "Application": parent, "Route": route,
                "Figma": links[0], "Screenshot": (link or fixture) + quote(str(screenshot)),
                "Source": (link or fixture) + "catalog-info.yaml",
                "EvidenceRevision": required_text(
                    annotations.get(CATALOG_PREFIX + "review-revision"), f"{key} review revision"
                ),
                "Current": True,
            }
    return screens


def compile_catalog(root, gitlab_url, group="", fixture_url="", verify_fixtures=False, *, config=None):
    if config is None:
        config = yaml.safe_load((root / "catalog.yaml").read_text())
    screens = load_screens(root, config["projects"], gitlab_url, group, fixture_url, verify_fixtures)
    traffic = json.loads((root / "fixtures" / "traffic.json").read_text())
    window = f"{traffic['from']} to {traffic['until']} (exclusive)"
    pageviews = traffic["pageviews"]
    for key, count in pageviews.items():
        if key not in screens or screens[key]["Kind"] != "screen" or type(count) is not int or count < 0:
            raise ValueError(f"invalid pageviews for {key}")
    for key, screen in screens.items():
        screen.update(
            Pageviews=pageviews.get(key),
            TrafficStatus=(
                "Measured" if key in pageviews
                else "No measurement" if screen["Kind"] == "screen"
                else "Component usage unavailable"
            ),
            TrafficWindow=window if key in pageviews else "",
        )

    assessments, reviews = {}, {}
    for definition in config["assessments"]:
        key = slug(definition["id"], "assessment ID")
        scope = sorted(set(definition["scope"]))
        if key in assessments or not scope or not set(scope) <= CATALOG_TYPES:
            raise ValueError(f"{key}: assessment must have a unique ID and a valid scope")
        question = required_text(definition["question"], f"{key} question")
        title = required_text(definition["title"], f"{key} title")
        version = revision(question)
        assessments[key] = {
            "Key": key, "Title": title, "Scope": ", ".join(scope), "Question": question,
            "Version": version, "Current": True,
        }
        for screen in screens.values():
            if screen["Kind"] not in scope:
                continue
            review_version = revision(version, screen["EvidenceRevision"])
            review_key = f"{screen['Key']}|{key}|{review_version}"
            reviews[review_key] = {
                "Key": review_key, "Screen": screen["Key"], "Assessment": title,
                "ScreenTitle": screen["Title"], "Owner": screen["Owner"],
                "Question": question, "Evidence": screen["Screenshot"], "Version": review_version,
                "Current": True,
            }
    return {"Screens": screens, "Assessments": assessments, "Reviews": reviews}


def plan(before, after):
    return {
        table: {
            "add": sorted(current.keys() - before[table].keys()),
            "change": sorted(
                key for key in current.keys() & before[table].keys() if current[key] != before[table][key]
            ),
            "retire": sorted(before[table].keys() - current.keys()),
        }
        for table, current in after.items()
    }


def markdown_plan(before, after, changes):
    headings = ["# Catalog preview", "", "| Records | Add | Update | Retire |",
                "| --- | ---: | ---: | ---: |"]
    for table, entries in changes.items():
        headings.append(f"| {table} | {len(entries['add'])} | {len(entries['change'])} | {len(entries['retire'])} |")
    lines = headings + ["", "## Affected reviews", ""]
    reviews = []
    for key, label, snapshot in (("add", "Add", after), ("change", "Update", after),
                                 ("retire", "Retire", before)):
        for row_key in changes["Reviews"][key]:
            row = snapshot["Reviews"][row_key]
            title = row["ScreenTitle"].replace("|", "\\|").replace("\n", " ")
            assessment = row["Assessment"].replace("|", "\\|").replace("\n", " ")
            reviews.append(f"| {label} | {title} (`{row['Screen']}`) | {assessment} |")
    if reviews:
        lines.extend(["| Change | Screen or component | Assessment |", "| --- | --- | --- |", *reviews])
    else:
        lines.append("No review rows will change.")
    return "\n".join(lines)


class Grist:
    def __init__(self, api_url, doc_id, key):
        self.url = f"{api_url.rstrip('/')}/docs/{quote(doc_id, safe='')}"
        self.headers = {"Authorization": f"Bearer {key}"}

    def get(self, path):
        return request(self.url + path, headers=self.headers)

    def apply(self, actions):
        return request(self.url + "/apply", headers=self.headers, payload=actions)


def column_options(table, column, kind):
    options = {"type": kind}
    if (table, column) == ("Reviews", "Verdict"):
        options["widgetOptions"] = json.dumps({
            "choices": ["Meets", "Needs work", "Unsure"],
            "choiceOptions": {
                "Meets": {"fillColor": "#d8eddf", "textColor": "#155737"},
                "Needs work": {"fillColor": "#ffe6d5", "textColor": "#803600"},
                "Unsure": {"fillColor": "#f9edc9", "textColor": "#624800"},
            },
        })
    if column in {"Figma", "Screenshot", "Source", "Evidence"}:
        options["widgetOptions"] = '{"widget":"HyperLink"}'
    return options


def schema_actions(grist, tables):
    actions = []
    for table, columns in TABLES.items():
        if table not in tables:
            definitions = [{"id": column, **column_options(table, column, kind)}
                           for column, kind in columns.items()]
            actions.append(["AddTable", table, definitions])
            continue
        existing = {column["id"]: column["fields"]["type"]
                    for column in grist.get(f"/tables/{table}/columns")["columns"]}
        for column, kind in columns.items():
            if column not in existing:
                actions.append(["AddColumn", table, column, column_options(table, column, kind)])
            elif existing[column] != kind:
                raise ValueError(f"{table}.{column} is {existing[column]}, expected {kind}. Migrate it first.")
    return actions


def acl_actions(grist):
    """Install the access rules on first use of a blank, dedicated document."""
    owner_only = "user.Access != OWNER"
    resources = grist.get("/tables/_grist_ACLResources/records")["records"]
    rules = grist.get("/tables/_grist_ACLRules/records")["records"]
    rules_by_resource = {
        (row["fields"]["resource"], row["fields"]["aclFormula"], row["fields"]["permissionsText"])
        for row in rules
    }
    actions = []
    # Explicit column update grants take priority over the table-level write deny.
    for table, columns, predicate, permissions in [
        ("Reviews", "Notes,Verdict", "user.Access == EDITOR and rec.Current", "+U"),
        *[(table, "*", owner_only, "-CUD") for table in TABLES],
        ("*", "*", owner_only, "-S"),
    ]:
        resource = next(
            (row["id"] for row in resources if (
                row["fields"]["tableId"], row["fields"]["colIds"]
            ) == (table, columns)),
            None,
        )
        if resource is None:
            resource = max([row["id"] for row in resources] + [0]) + 1
            resources.append({"id": resource, "fields": {"tableId": table, "colIds": columns}})
            actions.append(["AddRecord", "_grist_ACLResources", resource, {
                "tableId": table, "colIds": columns,
            }])
        if (resource, predicate, permissions) not in rules_by_resource:
            actions.append(["AddRecord", "_grist_ACLRules", None, {
                "resource": resource, "aclFormula": predicate, "permissionsText": permissions,
            }])
    return actions


def row_actions(table, current, records):
    stored = {}
    for record in records:
        key = required_text(record["fields"].get("Key"), f"{table} row {record['id']} key")
        if key in stored:
            raise ValueError(f"{table} contains duplicate key {key}")
        stored[key] = record
    actions = []
    for key, fields in current.items():
        existing = stored.get(key)
        if not existing:
            actions.append(["AddRecord", table, None, fields])
            continue
        updates = {name: value for name, value in fields.items() if existing["fields"].get(name) != value}
        if updates:
            actions.append(["UpdateRecord", table, existing["id"], updates])
    for key in sorted(stored.keys() - current.keys()):
        if stored[key]["fields"]["Current"]:
            actions.append(["UpdateRecord", table, stored[key]["id"], {"Current": False}])
    return actions


def publish(grist, catalog):
    tables = {table["id"] for table in grist.get("/tables")["tables"]}
    missing = TABLES.keys() - tables
    if missing and tables - {"Table1"}:
        raise ValueError("use a blank Grist document or a catalog initialized by this example")
    actions = schema_actions(grist, tables)
    for table, records in catalog.items():
        existing = grist.get(f"/tables/{table}/records")["records"] if table not in missing else []
        actions.extend(row_actions(table, records, existing))
    if actions:
        grist.apply(actions)
    acl = acl_actions(grist)
    if acl:
        grist.apply(acl)
    return {"catalogActions": len(actions), "accessActions": len(acl)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--gitlab-url", default=os.environ.get("GITLAB_URL", "https://gitlab.com"))
    parser.add_argument("--gitlab-group", default=os.environ.get("GITLAB_FIXTURE_GROUP", ""))
    parser.add_argument("--fixture-url", default=os.environ.get("FIXTURE_URL", ""))
    parser.add_argument("--verify-fixtures", action="store_true",
                        help="require GitLab metadata to match the checked-in fixture copies")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="validate inputs and print the catalog counts")
    preview = commands.add_parser("plan", help="preview changes without connecting to Grist")
    preview.add_argument("--base", type=Path, required=True)
    preview.add_argument("--format", choices=("json", "markdown"), default="json")
    commands.add_parser("publish", help="publish the catalog to a dedicated Grist document")
    args = parser.parse_args()
    options = (args.gitlab_url, args.gitlab_group, args.fixture_url, args.verify_fixtures)
    try:
        current = compile_catalog(args.root, *options)
        if args.command == "plan":
            before = compile_catalog(args.base, *options)
            result = plan(before, current)
            if args.format == "markdown":
                print(markdown_plan(before, current, result))
                return 0
        elif args.command == "publish":
            grist = Grist(*(required_text(os.environ.get(var), var) for var in (
                "GRIST_API_URL", "GRIST_DOC_ID", "GRIST_API_KEY"
            )))
            result = publish(grist, current)
        else:
            result = {table: len(rows) for table, rows in current.items()}
    except (ValueError, OSError, KeyError, TypeError, yaml.YAMLError) as error:
        print(f"catalog: {error}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
