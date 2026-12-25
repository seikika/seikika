#!/usr/bin/env python3
"""Render round 1's prompt template for round 4, with round 2's changes. `--check` fails when a committed prompt differs.

The template is experiments/setup-ab/prompts/template.md. Two phrases in it say
that both products run a published release, and Seikika's arm runs a development build. A third says
where the documentation is, and now also names the guide for this task, because the first practice run with
Backstage did not find its guide. Those three phrases are replaced for both arms before the arm's own
words are filled in.
"""

import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parents[1]
TEMPLATE = HERE.parent / "setup-ab/prompts/template.md"
PHRASES = {
    "the {PRODUCT} source at the {VERSION} release": "the {PRODUCT} source at {SOURCE}",
    "Its documentation is in `{DOCS}`.": "Its documentation is in `{DOCS}`, and `{GUIDE}` there is a guide for this task.",
    "1. {PRODUCT} {VERSION} answers on": "1. {PRODUCT}, {RUNS}, answers on",
}
ARMS = {
    "backstage": {
        "PRODUCT": "Backstage",
        "SOURCE": "the 1.58.0 release",
        "RUNS": "at version 1.58.0",
        "DOCS": "/source/docs",
        "GUIDE": "getting-started/catalog-files.md",
        "DOWNLOADS": "The npm and Yarn caches already hold what `@backstage/create-app` 0.9.5, the version for this release, downloads. `/downloads` is empty.",
        "API": "`GET /api/catalog/entities`",
    },
    "seikika": {
        "PRODUCT": "Seikika",
        "SOURCE": "a development commit after the 0.17.0 release",
        "RUNS": "from the program in `/downloads`",
        "DOCS": "/source/npm/site/src/content/docs",
        "GUIDE": "operators/catalog-files.md",
        "DOWNLOADS": "`/downloads` (read-only): the `seikika` program built from this source. The machine sets `SEIKIKA_RELEASES_URL`, so that `seikika install` finds this build's other programs. GitHub does not have them, because the build is not a release.",
        "API": "`GET /v1/entities?kind=…`",
    },
}

template = TEMPLATE.read_text()
for old, new in PHRASES.items():
    if template.count(old) != 1:
        sys.exit(f"the template no longer says: {old}")
    template = template.replace(old, new)
stale = []
for arm, values in ARMS.items():
    text = template
    for key, value in values.items():
        text = text.replace("{" + key + "}", value)
    path = HERE / "prompts" / f"{arm}.md"
    if "--check" in sys.argv:
        if not path.exists() or path.read_text() != text:
            stale.append(path.name)
    else:
        path.write_text(text)
if stale:
    sys.exit("stale: " + ", ".join(stale))
