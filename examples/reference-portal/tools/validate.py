#!/usr/bin/env python3
"""Validate the reference portal (or the portal directory given as the first argument) against the
JSON Schemas in the repo-root schema/ directory.

- seikika.yaml against crates/seikika-model/schema/manifest.schema.json
- every fixture line against crates/seikika-model/schema/connector-messages.schema.json
- every protocol transcript message against the connector message schema (actions included)
- cross-references: map rules name declared connectors/records, scorecards and actions name declared
  kinds, precedence lists only name sources that some map rule (or native) provides
Requires: pyyaml, jsonschema.
"""
import glob, importlib.util, json, os, sys
import jsonschema

# `python -I` (validate-parity.py) does not put this directory on sys.path.
_spec = importlib.util.spec_from_file_location(
    "yamlutil", os.path.join(os.path.dirname(os.path.abspath(__file__)), "yamlutil.py"))
_yamlutil = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_yamlutil)
load_yaml = _yamlutil.load

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCHEMAS = os.path.join(HERE, "..", "..", "crates", "seikika-model", "schema")
ROOT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else HERE   # portal to validate
def schema(name):
    s = json.load(open(os.path.join(SCHEMAS, name)))
    jsonschema.Draft202012Validator.check_schema(s)
    return jsonschema.Draft202012Validator(s, format_checker=jsonschema.FormatChecker())

errors = []
def check(validator, doc, where):
    for e in validator.iter_errors(doc):
        errors.append(f"{where}: {'/'.join(map(str, e.absolute_path))}: {e.message}")

manifest = load_yaml(os.path.join(ROOT, "seikika.yaml"))
# Loading fills each binding, a reserved kind's entry without fields, with the core's fields
# (docs/design/reserved-kinds.md §2.2).
_core = {k["name"]: k for k in load_yaml(os.path.join(SCHEMAS, "..", "reserved", "kinds.yaml"))["kinds"]}
for _k in manifest.get("kinds", []):
    if "fields" not in _k and _k.get("name") in _core:
        _k["fields"] = _core[_k["name"]]["fields"]
check(schema("manifest.schema.json"), manifest, "seikika.yaml")

conn = schema("connector-messages.schema.json")
n = 0
for path in sorted(glob.glob(os.path.join(ROOT, "fixtures", "*.ndjson"))):
    for i, line in enumerate(open(path), 1):
        if line.strip():
            check(conn, json.loads(line), f"{os.path.relpath(path, ROOT)}:{i}"); n += 1
for path in sorted(glob.glob(os.path.join(ROOT, "protocol", "*.ndjson"))):
    for i, line in enumerate(open(path), 1):
        if line.strip():
            env = json.loads(line)
            check(conn, env["msg"], f"{os.path.relpath(path, ROOT)}:{i}"); n += 1
            if env["msg"].get("command") == "run":
                # A valid transcript alone cannot reveal a dropped required field.
                without_id = {key: value for key, value in env["msg"].items() if key != "run_id"}
                if conn.is_valid(without_id):
                    errors.append(f"{os.path.relpath(path, ROOT)}:{i}: run command validates without run_id")

# Cross-references the schema can't express.
connectors = {c["name"]: set(c["records"]) for c in manifest.get("connectors", [])}
kinds = {k["name"]: k for k in manifest["kinds"]}
traits = {t["name"]: t for t in manifest.get("traits", [])}
for k in manifest["kinds"]:
    for interface in k.get("implements", []):
        if interface not in traits:
            errors.append(f"kind {k['name']}: unknown trait {interface}")
            continue
        for name, field in traits[interface]["fields"].items():
            concrete = k["fields"].get(name, {})
            same = all(concrete.get(prop) == field.get(prop) for prop in ("type", "items", "unit", "to"))
            if not same or set(concrete.get("values", [])) != set(field.get("values", [])):
                errors.append(f"kind {k['name']}: field {name} does not satisfy trait {interface}")
    for name, relation in k.get("relations", {}).items():
        targets = relation.get("to") if isinstance(relation, dict) else None
        for target in targets if isinstance(targets, list) else [targets]:
            if isinstance(target, str) and target not in kinds:
                errors.append(f"kind {k['name']}: relation {name} targets unknown kind {target}")
    provided = {"native"}
    for r in k.get("map", []):
        c, rk = r["from"].split("/")
        if c not in connectors or rk not in connectors[c]:
            errors.append(f"kind {k['name']}: map from {r['from']} names an undeclared connector/record")
        provided.add(r.get("source", f"connector:{c}"))
    srcs = k["sources"]
    for f, lst in [("default", srcs["default"])] + list(srcs.get("fields", {}).items()):
        if f != "default" and f not in k["fields"]:
            errors.append(f"kind {k['name']}: sources for undeclared field {f}")
        for s in lst:
            if s not in provided:
                errors.append(f"kind {k['name']}: source {s} for {f} is provided by no map rule")
for view in manifest.get("collections", []):
    trait = view.get("trait")
    members = view.get("kinds", [])
    if trait:
        members = [k for k in kinds if trait in kinds[k].get("implements", [])]
        if trait not in traits or not members:
            errors.append(f"collection {view['name']}: trait {trait} has no declared implementers")
    columns = list(view.get("columns", []))
    if "where" in view:
        columns.append(view["where"]["field"])
    for target in members:
        if target not in kinds:
            errors.append(f"collection {view['name']}: unknown kind {target}")
            continue
        for field in columns:
            # The Rust validator also checks the compiled field types after package extensions.
            if trait and field not in traits.get(trait, {}).get("fields", {}):
                errors.append(f"collection {view['name']}: field {field} is outside trait {trait}")
            if "." not in field and field not in kinds[target]["fields"]:
                errors.append(f"collection {view['name']}: missing shared field {target}.{field}")
for s in manifest.get("scorecards", []):
    if "trait" in s and s["trait"] not in traits:
        errors.append(f"scorecard {s['name']}: unknown trait {s['trait']}")
    if "kind" in s and s["kind"] not in kinds: errors.append(f"scorecard {s['name']}: unknown kind {s['kind']}")
    for r in s["rules"]:
        if r["level"] not in s["levels"]: errors.append(f"scorecard {s['name']}: rule {r['name']} has unknown level")
bundles = {b["name"] for b in manifest.get("ui", {}).get("bundles", [])}
for a in manifest.get("actions", []):
    if a["kind"] not in kinds: errors.append(f"action {a['name']}: unknown kind {a['kind']}")
    for name, lk in a.get("context", {}).items():
        if lk["kind"] not in kinds: errors.append(f"action {a['name']}: context {name} names unknown kind")
    if "ui" in a and a["ui"]["bundle"] not in bundles: errors.append(f"action {a['name']}: unknown UI bundle")
    for r in a.get("expect", {}).get("refresh", []):
        if r["connector"] not in connectors or r["kind"] not in connectors[r["connector"]]:
            errors.append(f"action {a['name']}: refresh names an undeclared connector/record")

# Action inputs must stay within the form-renderable subset (D58, docs/design/minimal-ui.md §4).
SCALAR = {"string", "integer", "number", "boolean"}
KEYS = {"type", "title", "description", "default", "examples", "enum", "enumFrom", "minLength", "maxLength",
        "pattern", "format", "minimum", "maximum", "items", "minItems", "maxItems", "uniqueItems",
        "properties", "required", "x-seikika-widget"}
def form_ok(schema, where, depth=0):
    # A form never sends fields it doesn't show, so closing an object is within the subset.
    closed = schema.get("type") == "object" and schema.get("additionalProperties") is False
    bad = set(schema) - KEYS - ({"additionalProperties"} if closed else set())
    if bad: errors.append(f"{where}: keywords outside the form subset: {sorted(bad)}")
    t = schema.get("type")
    if t == "object":
        if depth > 1: errors.append(f"{where}: objects may be nested one level only")
        for name, sub in schema.get("properties", {}).items(): form_ok(sub, f"{where}.{name}", depth + 1)
    elif t == "array":
        if schema.get("items", {}).get("type") not in SCALAR: errors.append(f"{where}: arrays must hold scalars")
    elif t not in SCALAR:
        errors.append(f"{where}: unsupported type {t!r}")
for a in manifest.get("actions", []):
    if a["inputs"].get("type") != "object": errors.append(f"action {a['name']}: inputs must be an object")
    form_ok(a["inputs"], f"action {a['name']} inputs")

for e in errors: print("ERROR", e)
print(f"validated seikika.yaml + {n} messages: {len(errors)} error(s)")
sys.exit(1 if errors else 0)
