"""Check the requests and stand-in answers of the tool packages against each vendor's API description.

    python3 contracts.py [--cache DIR]

The connector's tests refuse any request that `tools.json` does not hold, so its keys are the
requests the packages send. Each must be an operation the vendor describes, with parameters it
describes, and the stand-in's answer must fit the described one. The descriptions are downloaded at
pinned commits and not kept here: PagerDuty publishes its description without a license. Needs PyYAML.
"""

import argparse
import json
import re
import sys
import tempfile
import urllib.request
from pathlib import Path
from urllib.parse import parse_qsl, urlsplit

import yaml

HERE = Path(__file__).resolve().parent
TOOLS = HERE / "../../crates/seikika-connector-http/tests/fixtures/tools.json"
RAW = "https://raw.githubusercontent.com/"
AZURE = (
    RAW
    + "MicrosoftDocs/vsts-rest-api-specs/bbb87f6967ffbf35b1621aa7360c85c30b8ec728/specification/"
)
# The tool, its descriptions, and what a described path has in front of the package's.
DESCRIPTIONS = {
    "pagerduty": (
        [
            RAW
            + "PagerDuty/api-schema/3606b1991e04a67afa3535ffd21ee7e5780dc5c5/reference/REST/openapiv3.json"
        ],
        "",
    ),
    "sentry": (
        [
            RAW
            + "getsentry/sentry-api-schema/d8e95f7f3c95b8aa5f60983f6f2239b71ac529d6/openapi-derefed.json"
        ],
        "/api/0",
    ),
    "github-security": (
        [
            RAW + "github/rest-api-description/969698b2f8d0d511d3ed208a3868d0772d4f5df6"
            "/descriptions/api.github.com/api.github.com.json"
        ],
        "",
    ),
    "datadog": (
        [
            RAW
            + "DataDog/datadog-api-client-python/305059ce4bb822964580a3f389ce6a70da420900"
            "/.generator/schemas/v1/openapi.yaml"
        ],
        "",
    ),
    # The package's `url` already names the organization.
    "azure-devops": (
        [AZURE + "git/7.1/git.json", AZURE + "build/7.1/build.json"],
        "/{organization}",
    ),
}
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
TYPES = {
    str: {"string"},
    bool: {"boolean"},
    int: {"integer", "number"},
    float: {"number"},
}


class Description:
    def __init__(self, document: dict, prefix: str):
        self.document = document
        self.prefix = prefix

    def resolve(self, node: dict) -> dict:
        while "$ref" in node:
            at = self.document
            for key in node["$ref"][2:].split("/"):
                key = key.replace("~1", "/").replace("~0", "~")
                at = at[int(key)] if isinstance(at, list) else at[key]
            node = at
        return node

    def branches(self, node: dict) -> list[dict]:
        """A schema and everything it is composed of."""
        node = self.resolve(node)
        parts = [
            part for key in ("allOf", "anyOf", "oneOf") for part in node.get(key, [])
        ]
        return [node, *(branch for part in parts for branch in self.branches(part))]

    def undescribed(self, answer, node: dict, at: str = "answer") -> list[str]:
        """Where an answer has a field or a type that the description lacks. A null is let through:
        PagerDuty's own examples have them where its description does not allow any."""
        branches = self.branches(node)
        if isinstance(answer, dict):
            described = {
                name: inner
                for b in branches
                for name, inner in b.get("properties", {}).items()
            }
            if not described or at.endswith("._links"):
                # Azure DevOps describes no link's name. `web` is in the recorded answers.
                return []
            return [
                problem
                for name, value in answer.items()
                for problem in (
                    self.undescribed(value, described[name], f"{at}.{name}")
                    if name in described
                    else [f"{at}.{name} is not described"]
                )
            ]
        if isinstance(answer, list):
            items = next((b["items"] for b in branches if "items" in b), {})
            return [
                p
                for i, value in enumerate(answer)
                for p in self.undescribed(value, items, f"{at}[{i}]")
            ]
        types = {b["type"] for b in branches if isinstance(b.get("type"), str)}
        if answer is None or not types or types & TYPES[type(answer)]:
            return []
        return [f"{at} is {answer!r}, described as {' or '.join(sorted(types))}"]

    def operation(self, path: str) -> dict | None:
        found = []
        for template, methods in self.document["paths"].items():
            described = (
                template.removeprefix(self.prefix)
                if self.prefix.startswith("/{")
                else self.prefix + template
            )
            pattern = "".join(
                "[^/]+" if part.startswith("{") else re.escape(part)
                for part in re.split(r"(\{[^}]+\})", described)
            )
            if "get" in methods and re.fullmatch(pattern, path):
                shared = methods.get("parameters", [])
                found.append(
                    (template.count("{"), {**methods["get"], "shared": shared})
                )
        return min(found, key=lambda f: f[0])[1] if found else None

    def problems(self, request: str, answer) -> list[str] | None:
        """What is wrong with a request and its answer, or None for one that is not described."""
        url = urlsplit(request)
        operation = self.operation(url.path)
        if operation is None:
            return None
        parameters = [
            self.resolve(p)
            for p in operation["shared"] + operation.get("parameters", [])
        ]
        query = {p["name"]: p for p in parameters if p["in"] == "query"}
        sent = parse_qsl(url.query, keep_blank_values=True)
        found = [
            f"{name} is not a described parameter"
            for name, _ in sent
            if name not in query
        ]
        found += [
            f"{n} is required"
            for n, p in query.items()
            if p.get("required") and n not in dict(sent)
        ]
        for name, value in sent:
            parameter = query.get(name, {})
            described = self.resolve(parameter.get("schema", parameter))
            allowed = described.get("enum") or self.resolve(
                described.get("items", {})
            ).get("enum")
            if allowed and value not in map(str, allowed):
                found.append(f"{name}={value} is none of {allowed}")
        response = self.resolve(operation["responses"]["200"])
        # Swagger 2 has the schema on the response, OpenAPI 3 under the media type.
        content = response.get("content", {"": response})
        schema = self.resolve(next(iter(content.values())).get("schema", {}))
        if (
            schema.get("type") == "array"
            and isinstance(answer, dict)
            and "value" in answer
        ):
            # Azure DevOps describes the list and answers {"count": …, "value": the list}.
            answer = answer["value"]
        found += self.undescribed(answer, schema)
        return found


def download(url: str, cache: Path) -> dict:
    kept = cache / re.sub(r"\W+", "_", url)
    if not kept.exists():
        with urllib.request.urlopen(url, timeout=60) as response:
            kept.write_bytes(response.read())
    return (
        yaml.load(kept.read_bytes(), Loader)
        if url.endswith(".yaml")
        else json.loads(kept.read_bytes())
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path)
    cache = parser.parse_args().cache or Path(tempfile.mkdtemp())
    tools = json.loads(TOOLS.read_text())
    failed = 0
    for tool, (urls, prefix) in DESCRIPTIONS.items():
        descriptions = [Description(download(url, cache), prefix) for url in urls]
        for request, answer in tools[tool]["answers"].items():
            answers = [d.problems(request, answer) for d in descriptions]
            described = [a for a in answers if a is not None]
            problems = described[0] if described else ["not a described request"]
            failed += bool(problems)
            print(f"{'FAIL' if problems else 'ok  '} {tool} {request}")
            for problem in problems:
                print(f"       {problem}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
