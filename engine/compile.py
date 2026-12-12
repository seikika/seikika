"""Compile an explicitly enrolled set of portable standards."""
import argparse
from graphlib import CycleError, TopologicalSorter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

import yaml

from docs import render
from integrity import seal_bundle
from records import field_type, nonempty, object_digest
from yaml_input import InputError, UniqueLoader

ENGINE = Path(__file__).resolve().parent
ID = re.compile(r"[a-z][a-z0-9]*(?:-[a-z0-9]+)*")
KINDS = {"integer", "number", "boolean", "string"}
OPS = {"eq", "gt", "gte", "lt", "lte"}


def expect(ok, where, message):
    if not ok:
        raise InputError(f"{where}: {message}")


def shape(value, where, required, optional=()):
    expect(isinstance(value, dict), where, "expected a mapping")
    absent = set(required) - value.keys()
    extra = value.keys() - set(required) - set(optional)
    expect(not absent and not extra, where, f"missing keys {sorted(absent)}, unexpected keys {sorted(extra)}")


def strings(items, where):
    expect(isinstance(items, list) and all(nonempty(s) for s in items), where, "expected a list of strings")
    expect(len(items) == len(set(items)), where, "list has duplicates")


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def read_package(path):
    path = path/"standard.yaml" if path.is_dir() else path
    data = path.read_bytes()
    loader = UniqueLoader(data)
    try:
        document = loader.get_single_node()
        expect(isinstance(document, yaml.MappingNode), path, "expected one YAML mapping")
        pkg = loader.construct_document(document)
        clauses = next((v for k, v in document.value if k.value == "clauses"), None)
        expect(isinstance(clauses, yaml.SequenceNode), path, "expected clauses array")
        lines = [c.start_mark.line + 1 for c in clauses.value]
    finally:
        loader.dispose()
    return pkg, lines, data


def contracts(pkg, where):
    schemas = pkg["contracts"]
    expect(isinstance(schemas, dict) and schemas, where, "expected named contracts")
    indexed = {}
    for key, schema in schemas.items():
        spot = f"{where}.contracts.{key}"
        expect(ID.fullmatch(key), spot, "invalid contract ID")
        shape(schema, spot, ("version", "description", "fields"))
        expect(type(schema["version"]) is int and schema["version"] > 0, spot, "version must be a positive integer")
        expect(nonempty(schema["description"]), spot, "expected contract description")
        fields = schema["fields"]
        expect(isinstance(fields, dict) and fields, spot, "expected named fields")
        for name, field in fields.items():
            shape(field, f"{spot}.{name}", ("type", "unit", "description"))
            expect(isinstance(field["type"], str) and field["type"] in KINDS, spot, "unsupported field type")
            expect(nonempty(field["description"]) and nonempty(field["unit"]), spot, "missing field description or unit")
        indexed[f"{pkg['package']}#{key}@{schema['version']}"] = schema
    return indexed


def clause(raw, pkg, schemas, where):
    shape(raw, where, ("id", "title", "must", "rationale", "fix", "applies", "check"),
          ("requires", "seeAlso", "links"))
    expect(nonempty(raw["id"]) and ID.fullmatch(raw["id"]), where, "invalid clause ID")
    for key in ("title", "must", "rationale", "fix"):
        expect(nonempty(raw[key]), where, f"expected nonempty {key}")
    for key in ("requires", "seeAlso", "links"):
        raw.setdefault(key, [])
        strings(raw[key], where + "." + key)
    for link in raw["links"]:
        expect(link.startswith(("https://", "http://")), where, "expected HTTP(S) source link")
    applies = raw["applies"]
    shape(applies, where + ".applies", ("kind", "phases"), ("labels",))
    expect(nonempty(applies["kind"]), where, "missing subject kind")
    strings(applies["phases"], where + ".applies.phases")
    expect(applies["phases"], where, "no applicable phases")
    labels = applies.setdefault("labels", {})
    expect(isinstance(labels, dict) and all(isinstance(v, str) for v in labels.values()), where, "expected exact string labels")
    check = raw["check"]
    shape(check, where + ".check", ("contract", "all"))
    expect(nonempty(check["contract"]), where, "missing contract")
    ref = pkg["package"] + "#" + check["contract"]
    expect(ref in schemas, where, f"unknown local contract {ref}")
    expect(isinstance(check["all"], list) and check["all"], where, "expected at least one comparison")
    for term in check["all"]:
        shape(term, where + ".check.all", ("op", "field", "value"))
        op, name = term["op"], term["field"]
        fields = schemas[ref]["fields"]
        expect(nonempty(name) and name in fields, where, f"undeclared field {name!r}")
        kind = fields[name]["type"]
        expect(nonempty(op) and op in OPS, where, f"unknown comparison {op!r}")
        expect(op == "eq" or kind in ("integer", "number"), where, "ordering requires numeric fields")
        expect(field_type(term["value"], kind), where, f"value incompatible with {name}:{kind}")
    return {**raw, "id": pkg["package"]+"#"+raw["id"], "contract": ref}


def compile_packages(paths):
    sources, packages, schemas, clauses, origins = {}, {}, {}, {}, {}
    for path in paths:
        pkg, lines, data = read_package(path)
        shape(pkg, path, ("apiVersion", "package", "version", "title", "contracts", "clauses"))
        expect(pkg["apiVersion"] in ("openclausespec/v1alpha1", "standards.seikika.com/v1alpha1"),
               path, "unsupported apiVersion")
        name = pkg["package"]
        expect(nonempty(name) and ID.fullmatch(name), path, "invalid package ID")
        expect(name not in packages, path, f"duplicate package {name}")
        expect(nonempty(pkg["version"]) and nonempty(pkg["title"]), path, "version and title must be strings")
        expect(pkg["clauses"], path, "empty clauses")
        file = f"sources/{name}/standard.yaml"
        packages[name] = {"version": pkg["version"], "title": pkg["title"], "digest": digest(data), "file": file}
        sources[file] = data
        schemas.update(contracts(pkg, str(path)))
        for i, raw in enumerate(pkg["clauses"]):
            where = f"{path}:{lines[i]}"
            c = clause(raw, pkg, schemas, where)
            cid = c["id"]
            expect(cid not in clauses, where, f"duplicate clause {cid}")
            origins[cid] = {"id": cid, "package": name, "version": pkg["version"],
                            "packageDigest": packages[name]["digest"], "file": file, "pointer": f"/clauses/{i}",
                            "line": lines[i], "contract": c["contract"],
                            "definitionDigest": object_digest({"clause": c, "contract": schemas[c["contract"]]})}
            clauses[cid] = c
    for cid, c in clauses.items():
        for target in c["requires"] + c["seeAlso"]:
            expect(target in clauses, cid, f"unresolved relation {target}")
        for target in c["requires"]:
            expect(clauses[target]["applies"]["kind"] == c["applies"]["kind"], cid,
                   f"cross-kind prerequisite {target} requires an unsupported join")
    try:
        order = list(TopologicalSorter({k: sorted(clauses[k]["requires"]) for k in sorted(clauses)}).static_order())
    except CycleError as exc:
        raise InputError(f"prerequisite cycle: {' -> '.join(exc.args[1])}") from exc
    contract_digests = {ref: object_digest({"id": ref, "schema": schema}) for ref, schema in schemas.items()}
    for key in order:
        origins[key]["contractDigest"] = contract_digests[clauses[key]["contract"]]
        deps = {dep: origins[dep]["policyClosureDigest"] for dep in clauses[key]["requires"]}
        origins[key]["policyClosureDigest"] = object_digest({"id": key,
            "definitionDigest": origins[key]["definitionDigest"], "requires": deps})
    policy_digest = object_digest({key: o["policyClosureDigest"] for key, o in origins.items()})
    return {"apiVersion": "portable-bundle/1", "policyDigest": policy_digest, "packages": packages, "contracts": schemas, "contractDigests": contract_digests,
            "clauses": clauses, "origins": origins, "order": order}, sources


def write_tree(bundle, sources, destination):
    destination.mkdir(parents=True, exist_ok=True)
    for rel, data in sources.items():
        path = destination/rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    for name, obj in (("standard.json", bundle), ("source-map.json", bundle["origins"])):
        (destination/name).write_text(json.dumps(obj, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)+"\n")
    for name in ("validate.py", "records.py", "integrity.py"):
        shutil.copyfile(ENGINE/name, destination/name)
    render(bundle, destination)
    seal_bundle(destination, bundle)


def inventory(root):
    result = {}
    for path in root.rglob("*"):
        relative = path.relative_to(root).as_posix()
        if path.is_symlink():
            raise InputError(f"output contains a symlink: {relative}")
        if path.is_dir():
            result[relative] = None
        elif path.is_file():
            result[relative] = digest(path.read_bytes())
        else:
            raise InputError(f"unrecognized output entry: {relative}")
    return result


def emit(bundle, sources, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".standards-compile-", dir=destination.parent) as tmp:
        stage = Path(tmp)/"bundle"
        write_tree(bundle, sources, stage)
        if destination.is_symlink() or (destination.exists() and not destination.is_dir()):
            raise InputError("output must be a directory")
        try:
            # rename(2) atomically installs into a nonexistent or empty directory.
            os.replace(stage, destination)
        except OSError:
            if destination.is_dir() and not destination.is_symlink():
                if inventory(stage) == inventory(destination):
                    return
                raise InputError(f"{destination}: occupied output differs; choose a fresh --out directory")
            raise


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("packages", nargs="+", type=Path)
    cli.add_argument("--out", required=True, type=Path)
    args = cli.parse_args()
    try:
        bundle, sources = compile_packages(args.packages)
        emit(bundle, sources, args.out)
        print(f"Compiled {len(bundle['packages'])} packages and {len(bundle['clauses'])} clauses into {args.out}")
        return 0
    except (OSError, ValueError, yaml.YAMLError) as exc:
        print(f"ERROR {exc}", file=sys.stderr)
        return 3


if __name__ == "__main__":
    raise SystemExit(main())
