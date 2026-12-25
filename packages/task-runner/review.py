"""Emit advisory review subjects. Never execute commands from the inspected tree."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import sys

HERE = Path(__file__).resolve().parent
READER = runpy.run_path(str(HERE / "discover.py"))
TASKS = READER["TASKS"]
READ = READER["read"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def flag(value):
    # Do not evaluate Actions expressions, including arbitrary Boolean algebra.
    if isinstance(value, str):
        value = value.strip()
        if value.startswith("${{") and value.endswith("}}"):
            value = value[3:-2].strip()
        value = value.lower()
    if value in (True, "true"):
        return "true"
    if value in (False, "false"):
        return "false"
    return "expression"


def context(doc, job, step):
    events = doc.get("on", doc.get(True))
    spec = events.get("pull_request") if isinstance(events, dict) else None
    conditions = [flag(obj["if"]) for obj in (job, step) if "if" in obj]
    ignores = [flag(obj.get("continue-on-error", False)) for obj in (job, step)]
    if "false" in conditions:
        trigger = "disabled"
    elif not events:
        trigger = "unknown"
    elif not TASKS["_on_pull_request"](doc):
        names = [events] if isinstance(events, str) else list(events)
        trigger = "manual" if names == ["workflow_dispatch"] else "no-direct-pr"
    elif ("expression" in conditions or job.get("needs") or
          spec and (set(spec) - {"types"} or "synchronize" not in spec.get("types", []))):
        trigger = "conditional"
    else:
        trigger = "pr-declared"
    tolerance = "allowed" if "true" in ignores else "unknown" if "expression" in ignores else "default"
    return f"{trigger}, continue-on-error={tolerance}"


def workflows(root):
    contexts, delegated, files, commands = {}, [], [], {}
    for path in sorted(READER["local"](root, ".github/workflows").glob("*.y*ml")):
        name = path.relative_to(root).as_posix()
        files.append(name)
        READ(root, name)
        doc = TASKS["load_yaml"](path)
        for job_id, job in doc.get("jobs", {}).items():
            base = f"{name}#jobs.{job_id}"
            if "uses" in job:
                delegated.append(base)
                commands[base] = job["uses"]
            for index, step in enumerate(job.get("steps", [])):
                location = f"{base}.steps[{index}]"
                if "uses" in step:
                    delegated.append(location)
                    commands[location] = step["uses"]
                if "run" in step:
                    commands[location] = step['run']
                    contexts[location] = context(doc, job, step)
    return contexts, delegated, files, commands


def selections(root, rules, names, contents):
    selected = {key: {} for key in names}
    for rule in rules:
        key, _, glob = rule.partition("=")
        if (key not in selected or not glob or Path(glob).is_absolute()
                or ".." in Path(glob).parts or glob == "."):
            raise ValueError(f"expected a known subject and a relative glob: {rule}")
        found = {}
        for path in sorted(root.glob(glob)):
            name = path.relative_to(root).as_posix()
            READER["local"](root, name)
            if path.is_file():
                found[name] = digest(READ(root, name)) if contents else None
        for target in names if key == "all" else [key]:
            if target != "all":
                selected[target][glob] = found
    return selected


def subject(kind, name, data):
    fingerprint = digest(json.dumps(data, sort_keys=True).encode())[:12]
    return dict(type="record", kind=kind, externalId=f"{kind}:{name}",
                data=dict(data, name=name, hash=fingerprint))


def leads(name, rules, commands, routes):
    # A lexical hint can point at a wrapper or dynamic invocation. It cannot
    # establish a route. Keep hints out of the scored discovery inventory.
    tokens = [name, *(prefix[0] for prefix in rules["commands"] if len(prefix) == 1)]
    pattern = re.compile(r"(?<![a-z])(?:" + "|".join(map(re.escape, tokens)) + r")(?![a-z])", re.I)
    known = {r["location"] for r in routes if r["check"] == name}
    return sorted(loc for loc, cmd in commands.items()
                  if loc not in known and pattern.search(str(cmd)))


def sample(locations, full):
    if full or len(locations) <= 5:
        return locations
    return [*locations[:5], f"... {len(locations) - 5} more (run review.py . --full)"]


def records(root, watch=(), members=(), system=False, full=False, bindings=None):
    checks = json.loads((HERE / "checks.json").read_bytes())
    names = ["all", *checks, *(["system"] if system else [])]
    files = selections(root, watch, names, True)
    population = selections(root, members, ["all", *checks], False)
    contexts, delegates, workflows_read, commands = workflows(root)
    annotations = json.loads(READ(root, bindings)) if bindings else []
    if not isinstance(annotations, list):
        raise ValueError("expected a list of reviewed bindings")
    routes = READER["inventory"](root, checks, annotations)
    for caller, location, command in READER["callers"](root):
        if caller == "agent":
            commands[location] = command
    sources = [*workflows_read, *TASKS["AGENT_DOCS"], "mise.toml", ".mise.toml", "package.json"]
    if bindings:
        sources += [bindings, *(item["source"] for item in annotations)]
    inputs = {path: digest(raw) for path in sources if (raw := READ(root, path)) is not None}
    tools = {name: digest((HERE / name).read_bytes()) for name in
             ("review.py", "discover.py", "list-tasks.py", "checks.json")}
    unresolved = sorted({r["location"] + " " + r["status"] for r in routes
                         if r["caller"] == "ci" and r["status"] in ("unknown", "broken")})
    hashes = {}
    for name in sorted(checks):
        traces = []
        for r in routes:
            if r["check"] != name:
                continue
            where = r["location"]
            chain = " -> ".join(r["chain"]) or "direct"
            gate = " [" + contexts[where] + "]" if r["caller"] == "ci" else ""
            status = " [reviewed]" if r["status"] == "reviewed" else ""
            traces.append(f"{r['caller']} {where}{gate} {chain}{status}")
        row = subject("practice", name, dict(
            routes=sorted(set(traces)), workflows=workflows_read,
            unresolved=unresolved, delegates=delegates,
            leads=leads(name, checks[name], commands, routes),
            sources=json.dumps(inputs, sort_keys=True), reader=json.dumps(tools, sort_keys=True),
            watched=json.dumps(files[name], sort_keys=True),
            members=json.dumps(population[name], sort_keys=True)))
        # Display limits must never change which version the agent judged.
        for field in ("unresolved", "delegates"):
            row["data"][field] = sample(row["data"][field], full)
        hashes[name] = row["data"]["hash"]
        yield row
    if system:
        yield subject("system", "adoption", dict(
            practices=json.dumps(hashes, sort_keys=True),
            watched=json.dumps(files["system"], sort_keys=True)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path.cwd())
    parser.add_argument("--full", action="store_true", help="list every unresolved CI location")
    parser.add_argument("--bindings", help="digest-bound annotations relative to the inspected root")
    parser.add_argument("--system", action="store_true", help="include the maintainer review")
    parser.add_argument("--watch", action="append", default=[], metavar="SUBJECT=GLOB",
                        help="version by file names and contents")
    parser.add_argument("--members", action="append", default=[], metavar="SUBJECT=GLOB",
                        help="version by names alone")
    args = parser.parse_args()
    root = args.root.resolve(strict=True)
    if not root.is_dir():
        raise ValueError("expected a repository root")
    for record in records(root, args.watch, args.members, args.system, args.full, args.bindings):
        print(json.dumps(record))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError) as exc:
        sys.exit(f"Review unavailable: {exc}")
