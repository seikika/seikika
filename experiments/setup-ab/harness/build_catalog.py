#!/usr/bin/env python3
"""Lay Backstage's sample catalog out as one directory per repository, and write the truth.

    build_catalog.py <backstage source at v1.58.0> <out dir> <truth.json>

APIs whose definition is a `$text` file reference are left out, because Backstage does not resolve
those from a local file. Refs to them are removed with them.
"""

import json
import pathlib
import sys

import yaml

KINDS = ["API", "Component", "Domain", "Group", "Resource", "System", "User"]


def slug(ref):
    return ref.lower().split("/")[-1].split(":")[-1]


def main():
    source, out, truth_path = map(pathlib.Path, sys.argv[1:4])
    examples = source / "packages/catalog-model/examples"
    docs = []
    for path in sorted(examples.rglob("*.yaml")):
        for doc in yaml.safe_load_all(path.read_text()):
            if doc and doc.get("kind") in KINDS:
                docs.append(doc)
    apis = {
        d["metadata"]["name"]
        for d in docs
        if d["kind"] == "API" and isinstance(d["spec"].get("definition"), str)
    }
    where, seen = {}, set()
    for doc in docs:
        kind, name = doc["kind"], doc["metadata"]["name"]
        if (kind, name) in seen or doc["metadata"].get("namespace", "default") != "default":
            continue
        if kind == "API" and name not in apis:
            continue
        seen.add((kind, name))
        for key in ("providesApis", "consumesApis"):
            if key in doc["spec"]:
                doc["spec"][key] = [a for a in doc["spec"][key] if slug(a) in apis]
        if kind == "Component":
            target = f"{name}/catalog-info.yaml"
        elif kind in ("Group", "User"):
            target = "org/org.yaml"
        else:
            target = "platform/catalog-info.yaml"
        where.setdefault(target, []).append(doc)
    truth = {}
    for target, group in where.items():
        path = out / target
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(yaml.safe_dump_all(group, sort_keys=False, allow_unicode=True))
        for doc in group:
            row = {}
            if doc["kind"] == "Component":
                row = {"owner": slug(doc["spec"]["owner"]), "lifecycle": doc["spec"]["lifecycle"]}
            truth[f"{doc['kind'].lower()}:{doc['metadata']['name'].lower()}"] = row
    truth_path.write_text(json.dumps(truth, indent=1, sort_keys=True) + "\n")
    print(len(truth), "entities in", len(where), "files")


if __name__ == "__main__":
    main()
