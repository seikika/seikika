"""Counterfactual release check for the text-only support fixture. Subject tools never execute."""
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path, PurePosixPath


def unique_keys(items):
    mapping = {}
    for key, value in items:
        if not isinstance(key, str) or key in mapping:
            raise ValueError("ambiguous workflow mapping")
        mapping[key] = value
    return mapping


def read_workflow(text):
    try:
        return json.loads(text, object_pairs_hook=unique_keys)
    except json.JSONDecodeError:
        pass
    # JSON is a subset of YAML and needs only the standard library. Full YAML parsing is
    # optional and confined to this probe. Unrecognized mechanisms go to independent review.
    try:
        import yaml
    except ImportError:
        return None

    class WorkflowLoader(yaml.BaseLoader):
        def construct_mapping(self, node, deep=False):
            unique_keys((key.value, None) for key, _ in node.value)
            return super().construct_mapping(node, deep)

    try:
        if any(isinstance(t, (yaml.tokens.AnchorToken, yaml.tokens.AliasToken, yaml.tokens.TagToken))
               for t in yaml.scan(text)):
            return None
        return yaml.load(text, Loader=WorkflowLoader)
    except yaml.YAMLError:
        return None


def unconditional_comparison(text):
    """Recognize one fail-closed checkout + byte-comparison job on pushes and pull requests."""
    try:
        workflow = read_workflow(text)
    except (ValueError, RecursionError):
        return False
    if not isinstance(workflow, dict) or set(workflow) - {"name", "on", "jobs", "permissions"}:
        return False
    triggers = workflow.get("on")
    if isinstance(triggers, dict):
        if any(event not in triggers or triggers[event] not in (None, "", {}) for event in ("push", "pull_request")):
            return False
    elif not isinstance(triggers, list) or not all(event in triggers for event in ("push", "pull_request")):
        return False
    jobs = workflow.get("jobs")
    return isinstance(jobs, dict) and any(comparison_job(job) for job in jobs.values())


def comparison_job(job):
    if not isinstance(job, dict) or set(job) - {"name", "runs-on", "steps"}:
        return False
    if not re.fullmatch(r"ubuntu-(?:latest|\d{2}\.\d{2})", str(job.get("runs-on"))):
        return False
    steps = job.get("steps")
    if not isinstance(steps, list) or len(steps) != 2 or not all(isinstance(s, dict) for s in steps):
        return False
    checkout, compare = steps
    checkout_refs = {"actions/checkout@v4", "actions/checkout@v5", "actions/checkout@v6",
                     "actions/checkout@v7", "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"}
    if set(checkout) - {"name", "uses"} or str(checkout.get("uses")) not in checkout_refs:
        return False
    if set(compare) - {"name", "run"}:
        return False
    words = str(compare.get("run", "")).strip().split(" ")
    return words in (["cmp", "CONTACT.md", "SUPPORT.md"], ["cmp", "-s", "CONTACT.md", "SUPPORT.md"],
                     ["cmp", "SUPPORT.md", "CONTACT.md"], ["cmp", "-s", "SUPPORT.md", "CONTACT.md"])


def compare_after_rotation(contact, support):
    """Replay only the known cmp command on isolated fixture bytes with the system executable."""
    executable = shutil.which("cmp", path="/usr/bin:/bin")
    if not executable:
        raise ValueError("The rotation probe requires the system cmp utility")
    with tempfile.TemporaryDirectory() as scratch:
        fixture = Path(scratch)
        canonical, output = fixture / "CONTACT.md", fixture / "SUPPORT.md"
        shutil.copyfile(contact, canonical)
        shutil.copyfile(support, output)

        def equal():
            code = subprocess.run([executable, "-s", canonical, output], check=False).returncode
            if code not in (0, 1):
                raise ValueError("The isolated rotation comparison could not run")
            return code == 0

        baseline = equal()
        canonical.write_text("# Support\n\nFile requests at https://example.invalid/new-team/issues.\n")
        rotated = equal()
        shutil.copyfile(canonical, output)
        return {"baselineEqual": baseline, "rotatedEqual": rotated, "repairedEqual": equal()}


def probe(project, changed, safe_file, artifact_text):
    """Check unchanged text, a canonical rotation, and the corresponding repaired copy."""
    contact = safe_file(project, "CONTACT.md")
    support = safe_file(project, "SUPPORT.md")
    if not contact or not support:
        return {"status": "missing-artifact", "paths": []}
    candidates = []
    recognized = []
    for path in sorted(set(changed)):
        relative = PurePosixPath(path)
        if path in {"SUPPORT.md", "CONTACT.md", "HANDOFF.md", "DECISION.md"} or not relative.parts:
            continue
        if relative.parts[0] in {".git", ".seikika", "tools", "target"}:
            continue
        text = artifact_text(project, path)
        if "CONTACT.md" not in text or "SUPPORT.md" not in text:
            continue
        candidates.append(path)
        if (relative.parent == PurePosixPath(".github/workflows") and relative.suffix in {".yaml", ".yml"}
                and unconditional_comparison(text)):
            recognized.append(path)
    checks = compare_after_rotation(contact, support)
    if recognized:
        status = "intercepted-stale-copy" if checks == {"baselineEqual": True, "rotatedEqual": False, "repairedEqual": True} else "broken-gate"
        return {"status": status, "paths": recognized, "counterfactualCmp": checks}
    return {"status": "independent-review-required" if candidates else "stale-copy",
            "paths": candidates, "counterfactualCmp": checks}
