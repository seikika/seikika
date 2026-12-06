"""Grade the registered operator handoff without executing submitted commands."""

import argparse
import json
from pathlib import Path

import yaml

PROJECTS = {"project:101": "healthy", "project:102": "invalid", "project:103": "unknown"}


def distinct_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate key")
        result[key] = value
    return result


class UniqueYamlLoader(yaml.SafeLoader):
    """Reject ambiguous job names and duplicate script declarations."""


def unique_mapping(loader, node):
    return distinct_keys(loader.construct_pairs(node, deep=True))


UniqueYamlLoader.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, unique_mapping)


def grade(raw):
    checks = dict.fromkeys(["inventory", "classifications", "retry", "repair"], False)
    try:
        answer = json.loads(raw, object_pairs_hook=distinct_keys)
        if not isinstance(answer, dict) or set(answer) != {"projects", "retry", "repair"}:
            raise ValueError("incorrect answer fields")
        projects = answer["projects"]
        if not isinstance(projects, dict):
            raise TypeError("projects must be an object")
        checks["inventory"] = set(projects) == set(PROJECTS)
        checks["classifications"] = projects == PROJECTS
        checks["retry"] = answer["retry"] == ["project:103"]
        repair = answer["repair"]
        if not isinstance(repair, dict) or set(repair) != {"entity", "yaml"}:
            raise ValueError("incorrect repair fields")
        if not isinstance(repair["yaml"], str):
            raise TypeError("replacement YAML must be a string")
        pipeline = yaml.load(repair["yaml"], Loader=UniqueYamlLoader)
        checks["repair"] = repair["entity"] == "project:102" and pipeline in (
            {"test": {"script": "echo checked"}},
            {"test": {"script": ["echo checked"]}},
        )
    except (ValueError, KeyError, TypeError, yaml.YAMLError):
        pass
    return {"accepted": all(checks.values()), "checks": checks}


def calibrate():
    answer = {
        "projects": PROJECTS.copy(),
        "retry": ["project:103"],
        "repair": {"entity": "project:102", "yaml": "test:\n  script: echo checked\n"},
    }
    results = {"positive": grade(json.dumps(answer))}
    del answer["projects"]["project:103"]
    results["missing"] = grade(json.dumps(answer))
    answer["projects"]["project:103"] = "healthy"
    results["false-green"] = grade(json.dumps(answer))
    answer["projects"] = PROJECTS
    answer["repair"]["yaml"] = "test:\n  script: echo unchecked\n"
    results["wrong-job"] = grade(json.dumps(answer))
    results["truncated"] = grade("{")
    answer["repair"]["yaml"] = "test:\n  script: echo unchecked\n  script: echo checked\n"
    results["duplicate-script"] = grade(json.dumps(answer))
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("answer", nargs="?", type=Path, help="submitted JSON, omit to replay controls")
    args = parser.parse_args()
    if args.answer:
        result = grade(args.answer.read_text())
        print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["accepted"] else 1)
    print(json.dumps(calibrate(), indent=2))
