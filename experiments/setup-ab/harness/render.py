#!/usr/bin/env python3
"""Render prompts/template.md for both arms. `--check` fails when a committed prompt differs."""

import pathlib
import sys

PROMPTS = pathlib.Path(__file__).parents[1] / "prompts"
ARMS = {
    "backstage": {
        "PRODUCT": "Backstage",
        "VERSION": "1.58.0",
        "DOCS": "/source/docs",
        "DOWNLOADS": "The npm and Yarn caches already hold what `@backstage/create-app` 0.9.5, the version for this release, downloads. `/downloads` is empty.",
        "API": "`GET /api/catalog/entities`",
    },
    "seikika": {
        "PRODUCT": "Seikika",
        "VERSION": "0.17.0",
        "DOCS": "/source/npm/site/src/content/docs",
        "DOWNLOADS": "`/downloads` (read-only): the Linux programs of this release, as published, and the OpenFGA 1.22.1 server.",
        "API": "`GET /v1/entities?kind=…`",
    },
}

template = (PROMPTS / "template.md").read_text()
stale = []
for arm, values in ARMS.items():
    text = template
    for key, value in values.items():
        text = text.replace("{" + key + "}", value)
    path = PROMPTS / f"{arm}.md"
    if "--check" in sys.argv:
        if not path.exists() or path.read_text() != text:
            stale.append(path.name)
    else:
        path.write_text(text)
if stale:
    sys.exit("stale: " + ", ".join(stale))
