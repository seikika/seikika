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


def selections(root, rules, names, fingerprint=None, exclude=()):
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
            if path.is_file() and not any(path.match(pattern) for pattern in exclude):
                found[name] = fingerprint(READ(root, name)) if fingerprint else None
        for target in names if key == "all" else [key]:
            if target != "all":
                selected[target][glob] = found
    return selected


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate key in adoption baseline")
    return result


def invalid_constant(value):
    raise ValueError(f"invalid JSON number in adoption baseline: {value}")


# Guard the projection against changes to adoption.yaml in the package tests.
# Each group is one level, lowest first. The report stores only failed rules.
LEVELS = {
    "check-routes": ({"named"}, {"shared"}, {"routed"}),
    "gradual-javascript": ({"linted", "lint-clean"}, {"checked", "types-clean"}, {"converted"}),
    "gradual-rust": ({"clean"},),
}


def explained(row, groups):
    if not isinstance(row, dict) or set(row) - {"level", "failing"}:
        return False
    failed = row.get("failing", {})
    if not isinstance(failed, dict) or set(failed) - set.union(*groups):
        return False
    if any(value is not None and (type(value) is not int or value < 0) for value in failed.values()):
        return False
    # Only remove a shared level when the failures fully explain it.
    for prior, group in zip(("none", "bronze", "silver"), groups):
        if failed.keys() & group:
            return row.get("level") == prior
    return row.get("level") == "gold"


def projection(doc):
    if (not isinstance(doc, dict) or doc.get("format") != "seikika-report/v1"
            or doc.get("portal") != "adoption"
            or set(doc) != {"format", "portal", "results", "evidence"}):
        return None
    results, evidence = doc["results"], doc["evidence"]
    if (not isinstance(results, dict) or set(results) != set(LEVELS)
            or not isinstance(evidence, dict) or set(evidence) - set(results)):
        return None
    cards = {}
    for card, rows in results.items():
        keys = evidence.get(card, {})
        if not isinstance(rows, dict) or not isinstance(keys, dict) or keys.keys() - rows.keys():
            return None
        cards[card] = {}
        for entity, row in rows.items():
            if not explained(row, LEVELS[card]):
                return None
            failed, details = row.get("failing", {}), keys.get(entity, {})
            if not isinstance(details, dict) or details.keys() - failed.keys():
                return None
            for rule, items in details.items():
                if (not isinstance(items, list) or not all(isinstance(item, str) for item in items)
                        or len(items) != failed[rule]):
                    return None
            # Keep diagnostic keys alongside counts. A replacement at the
            # same count can change the justification for a verdict.
            cards[card][entity] = {rule: [count, details.get(rule)] for rule, count in failed.items()}
    split = {"lint": {}, "types": {}, "clippy": cards["gradual-rust"]}
    routes = cards["check-routes"]
    if set(routes) - {"practice:" + name for name in split}:
        return None
    lint, checked, converted = LEVELS["gradual-javascript"]
    for source, failures in cards["gradual-javascript"].items():
        for name, rules in (("lint", lint), ("types", checked | converted)):
            # Even a clean row carries membership evidence for both practices.
            split[name][source] = {key: failures[key] for key in failures.keys() & rules}
    return {name: [routes.get("practice:" + name), rows] for name, rows in split.items()}


def adoption(root, path, files):
    """Scope a known adoption.yaml report. Share unfamiliar evidence in full."""
    if Path(path).is_absolute() or ".." in Path(path).parts:
        raise ValueError("expected a relative adoption baseline path")
    raw = READ(root, path)
    if raw is None:
        raise ValueError(f"missing adoption baseline: {path}")
    split = projection(json.loads(raw, object_pairs_hook=unique, parse_constant=invalid_constant))
    for name in ("lint", "types", "clippy"):
        data = json.dumps(split[name], sort_keys=True).encode() if split else raw
        files[name]["baseline:" + path] = digest(data)


def judgment(raw):
    # Follow seikika_connect::assessment::hash. Preserve scalar spellings
    # (even YAML 1.1 words like "no"). Validation stays with assess check.
    import yaml

    def canonical(node):
        if isinstance(node, yaml.MappingNode):
            node.value.sort(key=lambda item: item[0].value)
            for _, value in node.value:
                canonical(value)
        elif isinstance(node, yaml.SequenceNode):
            for value in node.value:
                canonical(value)

    try:
        if any(isinstance(token, yaml.AliasToken) for token in yaml.scan(raw)):
            return digest(raw)
        doc = yaml.compose(raw, Loader=yaml.BaseLoader)
    except yaml.YAMLError as exc:
        raise ValueError("invalid assessment YAML") from exc
    if not isinstance(doc, yaml.MappingNode):
        raise ValueError("expected an assessment mapping")
    pins = ("subjectHash", "rubricHash", "at", "contributors")
    doc.value = [(k, v) for k, v in doc.value if k.value not in pins]
    canonical(doc)
    return digest(yaml.serialize(doc, canonical=True).encode())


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


def records(root, watch=(), members=(), system=False, full=False, bindings=None,
            adoption_baseline=None, judgments=None, exclude_member=()):
    checks = json.loads((HERE / "checks.json").read_bytes())
    names = ["all", *checks, *(["system"] if system else [])]
    files = selections(root, watch, names, digest)
    if adoption_baseline is not None:
        adoption(root, adoption_baseline, files)
    if judgments is not None:
        if not system:
            raise ValueError("--judgments requires --system")
        rows = selections(root, ["system=" + judgments], names, judgment)
        files["system"]["judgments:" + judgments] = rows["system"][judgments]
    population = selections(root, members, ["all", *checks], exclude=exclude_member)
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
    parser.add_argument("--adoption-baseline", help="scope an adoption.yaml baseline by practice")
    parser.add_argument("--judgments", metavar="GLOB", help="track assessment judgments in the system review")
    parser.add_argument("--exclude-member", action="append", default=[], metavar="GLOB",
                        help="exclude matching names from membership watches only")
    args = parser.parse_args()
    root = args.root.resolve(strict=True)
    if not root.is_dir():
        raise ValueError("expected a repository root")
    for record in records(root, args.watch, args.members, args.system, args.full, args.bindings,
                          args.adoption_baseline, args.judgments, args.exclude_member):
        print(json.dumps(record))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError) as exc:
        sys.exit(f"Review unavailable: {exc}")
