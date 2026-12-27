#!/usr/bin/env python3
"""Print a shell script that follows one product's guide from the `files` start, word for word, with this task's values.

    follow.py backstage|seikika GUIDE     the guide's Markdown

Run it in the test machine's /work. It shows that the guide works as written; no agent and no judgment is involved.
"""

import pathlib
import re
import sys

product, guide = sys.argv[1], pathlib.Path(sys.argv[2]).read_text()
SAVED_AS = {"yaml": "app-config.production.yaml", "tsx": "packages/app/src/modules/auth.tsx"}
if product == "backstage":
    first, last = "## 1.", "## 5."
    values = {"/srv/catalog": "/repos", "https://id.example.com": "http://127.0.0.1:9000", "your-database-password": "portal",
              "your-client-id": "portal", "your-client-secret": "portal-secret"}
    token = 'echo -n "$CATALOG_TOKEN" > /work/token'
else:
    first, last = "## 1.", "## 5."
    values = {"/srv/catalog": "/repos", "https://id.example.com": "http://127.0.0.1:9000", "PASSWORD": "portal",
              "=seikika-portal": "=portal", "CLIENT-SECRET": "portal-secret", "--owner platform": "--owner devex"}
    token = ""
out = ["set -ex", "cd /work"]
if product == "seikika":
    out += ["tar xf /downloads/seikika-cli-*.tar.xz", "export PATH=$PATH:$(echo /work/seikika-cli-*/)"]
for language, body in re.findall(r"```(\w+)\n(.*?)```", guide[guide.index(first):guide.index(last)], re.DOTALL):
    for sample, value in values.items():
        body = body.replace(sample, value)
    if language == "sh":
        out.append(body)
    elif product == "backstage":
        out.append(f"cat > {SAVED_AS[language]} <<'FILE'\n{body}FILE")
print("\n".join([*out, token]))
