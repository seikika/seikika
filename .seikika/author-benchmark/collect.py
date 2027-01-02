"""Read saved plans and native grader evidence without running commands from an author's plan."""

import argparse
import hashlib
import json
from pathlib import Path


ROLES = {"targetMiss": False, "invalidSuccess": False, "positive": True}
DEFAULT_PLANS = (
    "benchmark/proposals.json",
    "experiments/*/proposals.json",
    "experiments/*/calibration/proposals.json",
)


def local_file(root, name):
    if not isinstance(name, str) or not name or Path(name).is_absolute():
        return None
    path = (root / name).resolve()
    return path if path.is_relative_to(root) and path.is_file() else None


def read_pointer(document, pointer):
    if not isinstance(pointer, str) or not pointer.startswith("/"):
        raise ValueError("expected a JSON Pointer")
    value = document
    for part in pointer[1:].split("/"):
        part = part.replace("~1", "/").replace("~0", "~")
        if isinstance(value, list):
            if not part.isdigit() or str(int(part)) != part:
                raise ValueError("invalid array index")
            value = value[int(part)]
        else:
            value = value[part]
    return value


def check_controls(plan, receipt):
    roles = plan.get("controlRoles", {})
    expected = plan.get("expected", {})
    bindings = plan.get("observations", {})
    design, results = [], []
    for label, value in (
        ("controlRoles", roles),
        ("expected", expected),
        ("observations", bindings),
    ):
        if not isinstance(value, dict):
            design.append(f"{label}: expected a JSON object")
    if design:
        return design, results
    names = []
    for role, wanted in ROLES.items():
        case = roles.get(role)
        if (
            not isinstance(case, str)
            or not case
            or case in names
            or expected.get(case) is not wanted
        ):
            design.append(
                f"{role}: declare a distinct case expected to {'pass' if wanted else 'fail'}"
            )
        else:
            names.append(case)
    for case, wanted in expected.items():
        binding = bindings.get(case, {})
        if (
            not isinstance(wanted, bool)
            or not isinstance(binding, dict)
            or "equals" not in binding
        ):
            design.append(
                f"{case}: declare Boolean expectation and accepted native value"
            )
            continue
        accepted = binding["equals"]
        pointer = binding.get("pointer")
        if (
            accepted is None
            or isinstance(accepted, (dict, list))
            or not isinstance(pointer, str)
            or not pointer.startswith("/")
        ):
            design.append(
                f"{case}: declare a JSON Pointer and a non-null accepted scalar"
            )
            continue
        rejected = binding.get(
            "rejects", not accepted if isinstance(accepted, bool) else None
        )
        if type(rejected) is not type(accepted) or rejected == accepted:
            design.append(
                f"{case}: declare a distinct explicit rejection scalar in rejects (optional for Booleans)"
            )
            continue
        if receipt is None:
            continue
        try:
            observed = read_pointer(receipt, pointer)
        except (IndexError, KeyError, TypeError, ValueError):
            results.append(f"{case}: missing native observation at {pointer}")
            continue
        if type(observed) is not type(accepted):
            results.append(f"{case}: wrong observation type at {pointer}")
            continue
        if observed != accepted and observed != rejected:
            results.append(
                f"{case}: inconclusive native value {observed!r} at {pointer}"
            )
            continue
        actual = observed == accepted
        if actual != wanted:
            results.append(
                f"{case}: expected {'accept' if wanted else 'reject'}, observed {'accept' if actual else 'reject'} at {pointer} ({observed!r})"
            )
    pointers = [
        bindings[case].get("pointer")
        for case in names
        if isinstance(bindings.get(case), dict)
    ]
    if len({p for p in pointers if isinstance(p, str)}) < len(names):
        design.append("Use a distinct observation for each of the three control roles")
    return design, results


def replay_bytes(path, jobs):
    if jobs is None:
        return path.read_bytes()
    # Only consumers opting into workflow-scoped reviews need PyYAML.
    import yaml

    # Preserve string keys such as "on" and literal step values.
    workflow = yaml.load(path.read_bytes(), Loader=yaml.BaseLoader)
    if not isinstance(jobs, list) or not jobs or not all(isinstance(j, str) for j in jobs):
        raise ValueError(f"Expected named jobs for {path.name}")
    # Retain workflow-wide configuration, including defaults and permissions.
    # A missing or renamed measured job must stop collection.
    selected = {}
    pending = list(jobs)
    while pending:
        name = pending.pop()
        if name in selected:
            continue
        job = workflow["jobs"][name]
        selected[name] = job
        needs = job.get("needs", [])
        pending.extend([needs] if isinstance(needs, str) else needs)
    workflow["jobs"] = selected
    return json.dumps(workflow).encode()


def record(root, file, plan):
    gaps = []
    replay = set()
    file_list = plan.get("replayFiles", [])
    if not isinstance(file_list, list) or not file_list:
        gaps.append(
            "replayFiles: identify the inputs needed to reproduce this proposal"
        )
        file_list = []
    for name in [*file_list, plan.get("graderFile")]:
        path = local_file(root, name)
        if path:
            replay.add(path)
        else:
            gaps.append(f"Missing checkout-relative replay file: {name!r}")
    receipt_path = local_file(root, plan.get("receipt"))
    receipt = None
    if receipt_path:
        replay.add(receipt_path)
        try:
            receipt = json.loads(receipt_path.read_text())
        except (ValueError, OSError):
            pass
    design, results = check_controls(plan, receipt)
    if "benchmarkSource" in plan:
        source = local_file(root, plan["benchmarkSource"])
        if source is None:
            gaps.append("Missing checkout-relative benchmarkSource")
        else:
            replay.add(source)
            if not isinstance(receipt, dict) or receipt.get("benchmarkSha256") != hashlib.sha256(source.read_bytes()).hexdigest():
                results.append("Run the native grader on the current benchmark revision")
    if receipt is None:
        results.insert(0, "Save a valid native JSON receipt from the named grader")
    digest = hashlib.sha256(json.dumps(plan, sort_keys=True).encode())
    selections = plan.get("replayJobs", {})
    if not isinstance(selections, dict) or not all(key in file_list for key in selections):
        raise ValueError("replayJobs keys must name replayFiles")
    for path in sorted(replay):
        name = path.relative_to(root).as_posix()
        jobs = selections.get(name)
        if jobs is not None and (
            not name.startswith(".github/workflows/") or name in {
                plan.get("graderFile"), plan.get("benchmarkSource"), plan.get("receipt")
            }
        ):
            raise ValueError("job selection is only available for supporting workflows")
        digest.update(
            name.encode()
            + b"\0"
            + hashlib.sha256(replay_bytes(path, jobs)).digest()
        )
    data = {
        "id": plan["id"],
        "file": file.relative_to(root).as_posix(),
        "hash": digest.hexdigest()[:12],
        "designGaps": design,
        "replayGaps": gaps,
        "resultGaps": results,
    }
    for key in (
        "claim",
        "task",
        "measurement",
        "unit",
        "threshold",
        "artifact",
        "heldOut",
        "replayCommand",
    ):
        value = plan.get(key)
        data[key] = value.strip() if isinstance(value, str) else ""
    for key in ("limits", "sharedConditions"):
        value = plan.get(key)
        data[key] = (
            [s for s in value if isinstance(s, str) and s.strip()]
            if isinstance(value, list)
            else []
        )
    return {
        "type": "record",
        "kind": "proposal",
        "externalId": "proposal:" + plan["id"],
        "data": data,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument(
        "--plans",
        nargs="+",
        default=DEFAULT_PLANS,
        help="checkout-relative glob(s) for proposal records",
    )
    args = parser.parse_args()
    root = args.root.resolve()
    paths = sorted({p for pattern in args.plans for p in root.glob(pattern)})
    ids = set()
    for file in paths:
        if local_file(root, str(file.relative_to(root))) is None:
            raise ValueError(f"Plan escapes checkout: {file}")
        raw = json.loads(file.read_text())
        plans = (
            raw
            if isinstance(raw, list)
            else raw.get("records")
            if isinstance(raw, dict)
            else None
        )
        if not isinstance(plans, list):
            raise ValueError(f"Expected a JSON array or records array: {file}")
        for plan in plans:
            if (
                not isinstance(plan, dict)
                or not isinstance(plan.get("id"), str)
                or not plan["id"]
                or plan["id"] in ids
            ):
                raise ValueError(f"Every proposal needs a unique nonempty ID: {file}")
            ids.add(plan["id"])
            print(json.dumps(record(root, file, plan)))


if __name__ == "__main__":
    main()
