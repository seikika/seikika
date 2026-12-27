"""Find public files that declare a Backstage v1beta3 template, with GitHub code search through `gh`.

Writes search.json: repository, path, the commit of the hit, and the queries that found it.
Usage: python3 -I search.py DATA_DIR
"""

import json
import pathlib
import subprocess
import sys
import time

API_VERSION = '"scaffolder.backstage.io/v1beta3"'
# Code search returns at most 1000 hits for a query, so narrower queries reach files the broad ones cut off.
QUERIES = [
    "filename:template.yaml", "extension:yaml NOT filename:template.yaml", "extension:yml", '"publish:github" extension:yaml',
    '"publish:gitlab"', '"publish:azure"', '"publish:bitbucket"', '"publish:github:pull-request"', '"parseEntityRef"',
    '"fetch:cookiecutter"', '"each:"', '"http:backstage:request"',
]


def page(query, number):
    command = ["gh", "api", "-X", "GET", "search/code", "-f", f"q={query}", "-F", "per_page=100", "-F", f"page={number}"]
    for _ in range(6):
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        if done.returncode == 0:
            return json.loads(done.stdout)
        time.sleep(25)  # Secondary rate limit.
    print("failed", query, number, done.stderr[:200], file=sys.stderr)
    return None


def main():
    data = pathlib.Path(sys.argv[1])
    data.mkdir(parents=True, exist_ok=True)
    found = {}
    for index, terms in enumerate(QUERIES):
        for number in range(1, 11):
            result = page(f"{API_VERSION} {terms}", number)
            if result is None:
                break
            for item in result["items"]:
                repo = item["repository"]
                entry = found.setdefault((repo["full_name"], item["path"]), {
                    "repo": repo["full_name"], "path": item["path"], "ref": item["url"].split("ref=")[-1],
                    "fork": repo.get("fork"), "private": repo.get("private"), "q": [],
                })
                entry["q"].append(index)
            print(terms, number, len(result["items"]), result["total_count"], len(found), flush=True)
            (data / "search.json").write_text(json.dumps(list(found.values())))
            if len(result["items"]) < 100:
                break
            time.sleep(7)


if __name__ == "__main__":
    main()
