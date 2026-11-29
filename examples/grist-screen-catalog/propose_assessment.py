"""Validate and append one assessment definition in a catalog checkout."""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import textwrap
import unicodedata
from pathlib import Path

import yaml

from catalog import compile_catalog, required_text, slug

SCOPES = {
    "Screens": ["screen"],
    "Reusable components": ["ui-component"],
    "Screens and components": ["screen", "ui-component"],
}


def add_assessment(root, title, question, scope):
    title = required_text(title, "Assessment title").strip()
    question = required_text(question, "Review question").strip()
    if len(title) > 100 or len(question) > 1000:
        raise ValueError("Use up to 100 characters for the title and 1,000 for the question.")
    if scope not in SCOPES:
        raise ValueError("Choose Screens, Reusable components, or Screens and components.")
    normalized = unicodedata.normalize("NFKD", title).encode("ascii", "ignore").decode()
    key = slug(re.sub(r"[^a-z0-9]+", "-", normalized.lower()).strip("-"), "ID derived from the title")
    file = root / "catalog.yaml"
    original = file.read_text()
    config = yaml.safe_load(original)
    if any(definition["id"] == key or definition["title"].casefold() == title.casefold()
           for definition in config["assessments"]):
        raise ValueError(f"An assessment matching {title!r} already exists. Choose another title.")
    definition = {"id": key, "title": title, "scope": SCOPES[scope], "question": question}
    candidate = {**config, "assessments": [*config["assessments"], definition]}
    compile_catalog(root, "https://gitlab.com", config=candidate)
    sequence = next(value for name, value in yaml.compose(original).value if name.value == "assessments")
    if sequence.flow_style:
        updated = yaml.safe_dump(candidate, sort_keys=False, allow_unicode=True)
    else:
        lines = original.splitlines(keepends=True)
        end = len(lines) if sequence.end_mark.index == len(original) else sequence.end_mark.line
        entry = (
            f"- id: {key}\n"
            f"  title: {json.dumps(title, ensure_ascii=False)}\n"
            f"  scope: [{', '.join(definition['scope'])}]\n"
            f"  question: {json.dumps(question, ensure_ascii=False)}\n"
        )
        before = "".join(lines[:end])
        updated = before.rstrip("\n") + "\n" + textwrap.indent(entry, " " * sequence.start_mark.column)
        updated += "".join(lines[end:])
    if yaml.safe_load(updated) != candidate:
        raise ValueError("Could not preserve the catalog while appending the assessment.")
    file.write_text(updated)
    return key


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--title", default=os.environ.get("SEIKIKA_INPUT_TITLE"))
    parser.add_argument("--question", default=os.environ.get("SEIKIKA_INPUT_QUESTION"))
    parser.add_argument("--scope", choices=SCOPES, default=os.environ.get("SEIKIKA_INPUT_SCOPE"))
    args = parser.parse_args()
    try:
        key = add_assessment(Path(__file__).resolve().parent, args.title, args.question, args.scope)
    except (OSError, ValueError, yaml.YAMLError) as error:
        print(f"assessment: {error}", file=sys.stderr)
        return 1
    print(f"Added assessment {key}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
