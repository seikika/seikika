"""Parse the downloaded files into templates.json: one entry for each distinct template.

Two templates are the same when their parameters and steps are, so a copy in another repository counts once.
Usage: python3 -I templates.py DATA_DIR
"""

import hashlib
import json
import pathlib
import sys

import yaml

LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def main():
    data = pathlib.Path(sys.argv[1])
    entries = json.loads((data / "search.json").read_text())
    templates, seen, unreadable = [], set(), 0
    for entry in entries:
        source = data / "raw" / (hashlib.sha1(f"{entry['repo']}\t{entry['path']}".encode()).hexdigest()[:16] + ".yaml")
        if not source.exists():
            continue
        try:
            documents = [d for d in yaml.load_all(source.read_bytes(), Loader=LOADER) if isinstance(d, dict)]
        except Exception:  # noqa: BLE001 - any fault in a stranger's file only means that it is left out
            unreadable += 1
            continue
        for index, document in enumerate(documents):
            if document.get("kind") != "Template" or not str(document.get("apiVersion", "")).startswith("scaffolder.backstage.io/v1beta3"):
                continue
            spec = document.get("spec")
            identity = [spec.get("parameters"), spec.get("steps")] if isinstance(spec, dict) else 0
            digest = hashlib.sha1(json.dumps(identity, sort_keys=True, default=str).encode()).hexdigest()
            if digest in seen:
                continue
            seen.add(digest)
            templates.append({"repo": entry["repo"], "path": entry["path"], "ref": entry["ref"], "doc": index, "h": digest, "t": document})
    (data / "templates.json").write_text(json.dumps(templates, default=str))
    print(f"{len(entries)} files, {unreadable} unreadable, {len(templates)} distinct templates in {len({t['repo'] for t in templates})} repositories")


if __name__ == "__main__":
    main()
