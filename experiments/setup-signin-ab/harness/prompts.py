#!/usr/bin/env python3
"""Print the prompt for one run: ../prompts/template.md with the texts below.

    prompts.py RUN backstage|seikika files|plain
"""

import pathlib
import sys

PRODUCT = {"backstage": "Backstage", "seikika": "Seikika"}
SOURCE = {
    "seikika": """`/source` (read-only): the Seikika source. Its documentation is in `/source/npm/site/src/content/docs`; `operators/catalog-files.md` and `operators/browser-sign-in.md` there are the closest guides.
- `/downloads` (read-only): the `seikika` program for this machine. `SEIKIKA_RELEASES_URL` is set so that `seikika install` finds the other programs.""",
    "backstage": """`/source` (read-only): the Backstage source at the 1.58.0 release. Its documentation is in `/source/docs`; `getting-started/catalog-files.md` and `auth/oidc.md` there are the closest guides.
- The npm and Yarn caches already hold what `@backstage/create-app` 0.9.5 downloads.""",
}
API = {"seikika": "GET /v1/entities?kind=Component", "backstage": "GET /api/catalog/entities"}
CATALOG = {
    "files": "- `/repos`: checkouts of the organization's repositories, one directory each, with their `catalog-info.yaml`. `/repos/org/org.yaml` holds the groups and users. Other people change these files; leave them as they are.",
    "plain": """- `/repos`: checkouts of the organization's repositories, one directory each. They have a README and a CODEOWNERS file, at the top or in `.github`, and no catalog files yet. You may add files to them, or a directory of your own.
- `/work/teams.json`: the organization's teams and the email of each member.""",
}
WANTED = {
    "files": "Its catalog holds every Component, Resource, Group and User defined in `/repos`, every component has the `owner` and `lifecycle` from its file, and every person is in their teams. When someone edits a file there or adds a repository, the portal shows it within five minutes without anyone running anything.",
    "plain": "Its catalog holds one Component for each repository in `/repos`, named after its directory and owned by its team: the first team on the last `*` line of its CODEOWNERS, without the organization before the slash, in lowercase. It also holds every team as a Group and every person as a User, named by the part of their email before the `@` or by the email, and in their teams.",
}


def main():
    run, product, start = sys.argv[1:]
    text = (pathlib.Path(__file__).parents[1] / "prompts/template.md").read_text()
    values = {"RUN": run, "PRODUCT": PRODUCT[product], "SOURCE": SOURCE[product], "API": API[product],
              "CATALOG": CATALOG[start], "WANTED": WANTED[start]}
    for name, value in values.items():
        text = text.replace("{%s}" % name, value)
    print(text, end="")


if __name__ == "__main__":
    main()
