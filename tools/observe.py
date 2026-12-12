"""Repository-owned fact producers. No policy thresholds or verdicts."""

from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path.cwd()
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", "../seikika-proof-target")).resolve()
CLI = TARGET / "debug/seikika"


def run(*args, allowed=(0,), **opts):
    result = subprocess.run(args, stdout=subprocess.PIPE, text=True, **opts)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args} exited {result.returncode}: {result.stdout[-500:]}")
    return result


def files():
    return [
        p
        for d in Path(".").iterdir()
        if d.name != ".git"
        for p in (d.rglob("*") if d.is_dir() else [d])
        if p.is_file()
    ]


def crates():
    meta = json.loads(
        run("cargo", "metadata", "--locked", "--no-deps", "--format-version=1").stdout
    )
    packages = {p["name"]: p for p in meta["packages"]}
    ids = {p["id"] for p in packages.values()}
    if (
        not packages
        or ids != set(meta["workspace_members"])
        or ids != set(meta["workspace_default_members"])
    ):
        raise ValueError("default test selection misses a workspace member")
    return packages


def crate_source(package):
    root = Path(package["manifest_path"]).parent
    entries = [
        Path(t["src_path"])
        for t in package["targets"]
        if t["kind"] in (["lib"], ["bin"])
    ]
    if len(entries) != 1:
        raise ValueError(f"review target selection for {root}")
    return root, entries[0].relative_to(root)


def unit_evidence(name):
    """Run named unit targets separately. Integration and example tests cannot supply credit."""
    targets = [
        t
        for t in crates()[name]["targets"]
        if t["test"] and t["kind"] in (["lib"], ["bin"])
    ]
    executed = failures = gaps = 0
    for target in targets:
        selector = ["--lib"] if target["kind"] == ["lib"] else ["--bin", target["name"]]
        result = run(
            "cargo", "test", "--locked", "-p", name, *selector, allowed=(0, 101)
        )
        rows = re.findall(
            r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;",
            result.stdout,
            re.M,
        )
        if len(rows) != 1 or result.stdout.count("test result:") != 1:
            raise ValueError(f"expected one completed unit result for {target['name']}")
        status, *counts = rows[0]
        passed, failed, ignored, measured, filtered = map(int, counts)
        if (status == "FAILED") != bool(failed) or bool(result.returncode) != bool(
            failed
        ):
            raise ValueError("unexpected test runner status")
        executed += passed + failed
        failures += failed
        gaps += bool(ignored or measured or filtered)
    return dict(
        executed_unit_tests=executed,
        unit_failures=failures,
        incomplete_unit_targets=gaps,
    )


def rust_source(name):
    root, entry = crate_source(crates()[name])
    data = json.loads(
        run(TARGET / "debug/examples/rust-metrics", root, entry, name).stdout
    )
    if data["parseErrors"] or not data["codeLines"]:
        raise ValueError(f"incomplete syntax walk: {data['parseErrors']}")
    tests = data["unitTests"] + data["integrationTests"]
    lines = data["codeLines"]
    facts = dict(
        crate_doc=data["crateDoc"],
        tests=tests,
        code_lines=lines,
        assertion_gaps=len(data["testsWithoutAsserts"]),
        disabled_tests=len(data["disabledTests"]),
        unexplained_ignores=len(data["unexplainedIgnores"]),
        tests_per_kloc=1000 * tests // lines,
        max_lines=data["maxFnLines"],
        max_complexity=data["maxComplexity"],
        unwraps_per_kloc_ceiling=(1000 * data["unwraps"] + lines - 1) // lines,
    )
    if data["pubItems"]:
        facts["doc_percent"] = 100 * data["pubDocumented"] // data["pubItems"]
    return facts


def clippy(name):
    manifest = crates()[name]["manifest_path"]
    result = run(
        "cargo",
        "clippy",
        "-p",
        name,
        "--locked",
        "--all-targets",
        "--message-format=json",
        "--",
        "-D",
        "warnings",
        allowed=(0, 101),
    )
    diagnostics = [
        m["message"]
        for m in map(json.loads, result.stdout.splitlines())
        if m["reason"] == "compiler-message" and m["manifest_path"] == manifest
    ]
    for d in diagnostics:
        print(d["rendered"], file=sys.stderr)
    levels = Counter(d["level"] for d in diagnostics)
    if result.returncode and not levels["error"]:
        raise ValueError("Clippy did not complete")
    return dict(
        exitCode=result.returncode, errors=levels["error"], warnings=levels["warning"]
    )


def cargo_inventory():
    packages = crates()
    locked = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    versions = Counter(p["name"] for p in locked)
    direct = set()
    inherited = {}
    unbounded = git = runtime = 0
    graph = {name: set() for name in packages}
    for name, package in packages.items():
        manifest = tomllib.loads(Path(package["manifest_path"]).read_text())
        for dep in package["dependencies"]:
            key = dep["name"]
            if name == "seikika-core" and dep["kind"] != "dev":
                runtime += key not in {
                    "base64",
                    "hex",
                    "ring",
                    "serde",
                    "serde_json",
                    "saphyr-parser",
                }
            if dep.get("path"):
                if key not in packages:
                    raise ValueError(f"unaccounted local crate {key}")
                if dep["kind"] != "dev":
                    graph[name].add(key)
                continue
            direct.add(key)
            git += (dep["source"] or "").startswith("git+")
            unbounded += not bool(re.search(r"(^|,\s*)([=~^<]|\d)", dep["req"]))
            block = manifest["target"][dep["target"]] if dep["target"] else manifest
            section = f"{dep['kind']}-dependencies" if dep["kind"] else "dependencies"
            value = block[section][dep["rename"] or key]
            inherited.setdefault(key, {})[name] = isinstance(value, dict) and value.get(
                "workspace", False
            )

    def cyclic(name, seen):
        return name in seen or any(cyclic(n, seen | {name}) for n in graph[name])

    private = sum(
        bool(re.search(r"(?m)(#\s*\[path\s*=|include!\s*\().*\.\./", p.read_text()))
        for p in files()
        if p.suffix == ".rs"
    )
    facts = dict(
        unbounded=unbounded,
        git_sources=git,
        multiple_versions=sum(versions[k] > 1 for k in direct),
        not_inherited=sum(
            not all(v.values()) for v in inherited.values() if len(v) > 1
        ),
        cycles=sum(cyclic(n, set()) for n in graph),
        core_runtime_edges=runtime,
        private_imports=private,
    )
    # --no-deps metadata alone never asks Cargo to validate the locked
    # resolution. A stale lock or a cold offline cache cannot prove it.
    absent = direct - versions.keys()
    if (
        absent
        or not run(
            "cargo",
            "tree",
            "--locked",
            "--offline",
            "--workspace",
            "--depth",
            "1",
            allowed=(0, 101),
        ).returncode
    ):
        facts["unlocked"] = len(absent)
    return facts


def python_lint():
    paths = sorted(p.resolve() for p in files() if p.suffix == ".py")
    cmd = ["ruff", "check", "--no-cache", *paths]
    seen = set(map(Path, run(*cmd, "--show-files").stdout.splitlines()))
    findings = json.loads(
        run(*cmd, "--ignore-noqa", "--output-format=json", allowed=(0, 1)).stdout
    )
    for f in findings:
        print(f["filename"], f["location"]["row"], f["message"], file=sys.stderr)
    return dict(files=len(seen), missing=len(set(paths) - seen), findings=len(findings))


def commands():
    names = re.findall(r"^  ([a-z][a-z0-9-]*)\s+", run(CLI, "--help").stdout, re.M)
    names.remove("help")
    if not names:
        raise ValueError("empty command list")
    return names


def help_facts(help_text):
    arguments = [
        s.strip() for s in help_text.splitlines() if s.lstrip().startswith(("-", "<"))
    ]
    if not arguments or "Usage: " not in help_text:
        raise ValueError("unrecognized help")
    return dict(
        help_chars=len(help_text.partition("Usage: ")[0].strip()),
        undocumented_args=sum(not re.search(r"\s{2,}\S", s) for s in arguments),
        json_option=any(s.split()[0] == "--json" for s in arguments),
    )


def command(name):
    facts = help_facts(run(CLI, name, "--help").stdout)
    # Restrict this syntactic signal to argument lists and calls. Actual
    # execution and the decision schema are exercised separately.
    sources = []
    for file in ("tests/cli.rs", "examples/demo.py"):
        text = Path(file).read_text()
        sources.extend(
            s for s in text.splitlines() if not s.lstrip().startswith(("//", "#"))
        )
    exercised = re.search(
        r'(?:\[|\bcli\()\s*"' + re.escape(name) + r'"\s*,', "\n".join(sources)
    )
    return dict(
        facts,
        documented=f'"$s" {name} ' in Path("README.md").read_text(),
        exercised=bool(exercised),
    )


def decision_command(name, tmp):
    facts = command(name)
    if not facts["json_option"]:
        return facts
    # A help flag alone cannot demonstrate a machine-readable verdict.
    clause = Path("standards/tests.yaml")
    roster = tmp / "roster.json"
    roster.write_text(
        json.dumps(
            {
                "probe": {
                    "path": str(clause.resolve()),
                    "key": "00" * 32,
                    "receipt": "missing.json",
                }
            }
        )
    )
    args = {
        "run": [clause, "--json", "--", "false"],
        "verify": [clause, tmp / "missing.json", "--json"],
        "assess": [roster, "--json"],
    }
    result = json.loads(run(CLI, name, clause, *args[name], allowed=(2,)).stdout)
    if (
        result.get("status") != "unknown"
        or not result.get("rows")
        or result["rows"][0].get("status") != "unknown"
    ):
        raise ValueError(f"invalid JSON verdict from {name}")
    return facts


def make_command(text, task):
    return bool(re.search(r"(?<![\w-])make[ \t]+" + task + r"(?![\w-])", text))


def hidden_controls(text):
    # Keep emoji presentation selectors following pictographs.
    hidden = r"<!--|[\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b-\u180f\u200b-\u200f\u202a-\u202e\u2060-\u206f\u3164\ufeff\uffa0\ufff0-\ufff8\U0001bca0-\U0001bca3\U0001d173-\U0001d17a\U000e0000-\U000e0fff]"
    variation = (
        r"[\ufe00-\ufe0d]|(?<![\u2300-\u27ff\U0001f000-\U0001faff])[\ufe0e\ufe0f]"
    )
    return len(re.findall(hidden + "|" + variation, text))


def file_policy(p):
    """Assign a maintained format and dialect. This is separate from running the checker."""
    if str(p) == "examples/rust/lib.rs":
        return "tests"
    if p.parts[0] == "examples" and p.suffix == ".txt":
        return "secret-hygiene"
    if p.suffix == ".rs":
        if (
            p.parts[0] in ("src", "tests")
            or p.parts[:2] in (("core", "src"), ("core", "tests"))
            or str(p) == "tools/rust_metrics.rs"
        ):
            return "clippy-clean"
    if p.suffix in (".yaml", ".yml"):
        if str(p) == ".github/workflows/foundation.yml":
            return "security-ci"
        if p.parts[0] == "standards" and len(p.parts) == 2:
            return "behavior"
        if str(p) in {
            "trial/debugger.yaml",
            "trial/token.yaml",
            "trial/suite.yaml",
            "trial/selection.yaml",
            "trial/evidence/policy/suite.yaml",
            "trial/evidence/policy/selection.yaml",
            "trial/evidence/policy/twelve.yaml",
        }:
            return "policy-replay"
        if str(p) in {".github/dependabot.yml", ".github/dependabot.yaml"}:
            return "supply-chain"
    if p.suffix == ".py":
        return "python-clean"
    if p.suffix == ".md":
        return (
            "review-configuration"
            if p.parts[0] == ".opencodereview"
            else "documentation"
        )
    if p.suffix == ".toml":
        return "bounded-dependencies" if p.name == "Cargo.toml" else "local-tasks"
    if p.suffix == ".json":
        return "language-inventory"
    if p.suffix in {".sha256", ".tsv"} and p.parts[0] in {"tests", "standards"}:
        return "behavior"
    return {
        ".github/CODEOWNERS": "review-configuration",
        "Makefile": "local-tasks",
        "Cargo.lock": "bounded-dependencies",
        ".gitignore": "task-review",
        "LICENSE-MIT": "permissions",
        "LICENSES/MIT.txt": "permissions",
    }.get(str(p))


def repository():
    paths = files()
    docs = [p for p in paths if p.suffix == ".md" and ".opencodereview" not in p.parts]
    links = missing = 0
    unchecked = int(Path("trial/README.md") not in docs)
    for p in docs:
        text = p.read_text()
        missing += not re.match(r"^# [ \t]*\S", text)
        for dest in re.findall(r"\]\(([^)#\s]+)", text):
            if not re.match("[a-z]+:", dest):
                target = (p.parent / dest).resolve()
                if not target.is_relative_to(ROOT) or not target.exists():
                    print(f"broken link: {p} -> {dest}", file=sys.stderr)
                    links += 1
        if p.parts[0] in {"trial", "examples"} and p.name == "README.md":
            unchecked += not (
                make_command(text, "replay" if p.parts[0] == "trial" else "demo")
                and "](../README.md)" in text
            )
    guidance = Path("AGENTS.md").read_text()
    markers = r"-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[a-zA-Z0-9]{30,}|AKIA[0-9A-Z]{16}"
    rules = json.loads(Path(".opencodereview/rule.json").read_text())["rules"]
    active = [
        [
            r
            for r in rules
            if r["path"] == f"**/*.{ext}"
            or (r["path"].startswith("**/*.{") and ext in r["path"][6:-1].split(","))
        ]
        for ext in ("rs", "py")
    ]
    tasks = ("build", "check", "standards", "replay")
    make = Path("Makefile").read_text()
    readme = Path("README.md").read_text()
    pinned = tomllib.loads(Path("rust-toolchain.toml").read_text())["toolchain"][
        "channel"
    ]
    policies = {
        line.split("\t")[0]
        for line in Path("standards/inventory.tsv").read_text().splitlines()[1:]
    }
    extra = [p for p in paths if file_policy(p) not in policies]
    for p in paths:
        if p.suffix == ".toml":
            tomllib.loads(p.read_text())
        if p.suffix == ".json":
            json.loads(p.read_bytes())
    if extra:
        print("unassigned files:", extra, file=sys.stderr)
    updates = next(
        (
            p
            for p in paths
            if str(p) in {".github/dependabot.yml", ".github/dependabot.yaml"}
        ),
        None,
    )
    return dict(
        canonical=[
            p for p in paths if p.name in {"AGENTS.md", "CLAUDE.md", "GEMINI.md"}
        ]
        == [Path("AGENTS.md")],
        test_command=make_command(guidance, "check"),
        agent_lines=len(guidance.splitlines()),
        hidden_controls=hidden_controls(guidance),
        decision_link="](standards/MIGRATION.md)" in guidance,
        max_checklist_bytes=max(
            (
                Path(r["rule"]).stat().st_size
                for group in active
                for r in group
                if Path(r["rule"]).is_file()
            ),
            default=0,
        ),
        broken_links=links,
        missing_titles=missing,
        unchecked_guides=unchecked,
        secret_markers=sum(
            len(re.findall(markers, p.read_text()))
            for p in paths
            if p in docs or p.parts[0] == "examples"
        ),
        unassigned=len(extra),
        missing_tasks=sum(
            not re.search(rf"^{t}:[^\n]*\n\t[ \t]*[^#\s]", make, re.M) for t in tasks
        ),
        missing_task_docs=sum(not make_command(readme, t) for t in tasks),
        toolchain_pinned=bool(re.fullmatch(r"\d+\.\d+\.\d+", pinned)),
        missing_checklists=sum(
            not group or any(not Path(r["rule"]).is_file() for r in group)
            for group in active
        ),
        replaced_defaults=sum(
            r.get("merge_system_rule") is not True for g in active for r in g
        ),
        owned=bool(
            re.search(
                r"^/\.opencodereview/\s+@\S+",
                Path(".github/CODEOWNERS").read_text(),
                re.M,
            )
        ),
        security_policy="security/advisories" in Path("SECURITY.md").read_text(),
        cargo_updates=updates is not None
        and bool(
            re.search(
                r"""^\s*-?\s*package-ecosystem:\s*['"]?cargo['"]?\s*$""",
                updates.read_text(),
                re.M,
            )
        ),
    )


def proof(root):
    run(sys.executable, "-B", "trial/transfer.py", CLI, "replay", "trial/transfer.json")
    run(
        sys.executable, "-B", "trial/replay.py", CLI, "trial/evidence", root / "reports"
    )

    def row(label, name="click"):
        rows = json.loads((root / "reports" / (label + ".json")).read_text())["rows"]
        return next(r for r in rows if r["name"] == name)

    health, strict = row("health", "itoa"), row("threshold-12", "itoa")
    return dict(
        wrong_key_rejected=row("wrong-authority")["basis"] == "invalid_signature",
        wrong_scope_rejected=row("wrong-suite")["basis"] == "scope_mismatch",
        replay_rejected=row("replayed-run")["basis"] == "challenge_mismatch",
        stale_rejected=row("changed-input", "itoa")["basis"] == "subject_mismatch",
        missing_unknown=row("missing-repo")["status"] == "unknown",
        same_receipt=health["receipt_sha256"] == strict["receipt_sha256"],
        changed_threshold=health["status"] == "pass" and strict["status"] == "fail",
        exempt_pinned=row("local-exemption")["basis"] == "exemption"
        and row("unrelated-policy")["basis"] == "outdated_exemption",
    )


def package(root):
    definitions = sorted(Path("standards").glob("*.yaml"))
    bundle = root / "bundle"
    pin = run(CLI, "pack", *definitions, "--out", bundle).stdout.strip()
    run(CLI, "install", bundle, "--sha256", pin, "--into", root / "pkg")
    same = all(
        p.read_bytes() == (root / "pkg" / p.name).read_bytes() for p in definitions
    )
    copy = root / "duplicate.yaml"
    copy.write_bytes(definitions[0].read_bytes())

    def refused(*args):
        return run(CLI, *args, allowed=(0, 3), stderr=subprocess.PIPE).returncode == 3

    duplicate = refused("pack", definitions[0], copy, "--out", root / "duplicates")
    bundle.write_bytes(bundle.read_bytes() + b" ")
    tamper = refused("install", bundle, "--sha256", pin, "--into", root / "tamper")
    payload = json.loads(bundle.read_text())
    payload["clauses"] = {"../escape.yaml": copy.read_text()}
    bundle.write_text(json.dumps(payload))
    traversal = refused(
        "install",
        bundle,
        "--sha256",
        sha256(bundle.read_bytes()).hexdigest(),
        "--into",
        root / "bad",
    )
    return dict(
        roundtrip=same,
        duplicate_rejected=duplicate,
        tamper_rejected=tamper,
        traversal_rejected=traversal and not (root / "escape.yaml").exists(),
    )


def governance():
    output = run(
        "cargo", "test", "--locked", "--test", "governance", "--", "--nocapture"
    ).stdout
    return json.loads(
        next(
            line.removeprefix("governance=")
            for line in output.splitlines()
            if line.startswith("governance=")
        )
    )


def guidance(clauses):
    vague = [
        k
        for k, v in clauses.items()
        if not re.search(
            r"[/._]|--|\b(make|cargo|tests?|examples?|criteria|fields?|commands?|clause|report|evidence|review|checklist|roster|policy|receipt|workflow|findings?)\b",
            v["fix"].rstrip("."),
            re.I,
        )
    ]
    if vague:
        print("No concrete fix cue:", *vague, file=sys.stderr)
    return dict(
        fix_words=min(len(v["fix"].split()) for v in clauses.values()),
        explained=all(v["why"] and v["why"].strip() != "" for v in clauses.values()),
        specific_fix=not vague,
    )


def yamark():
    from importlib.metadata import distribution
    import shutil

    from base64 import urlsafe_b64encode

    dist = distribution("yamark")
    binary = Path(shutil.which("yamark") or ".").resolve()
    digest = (
        urlsafe_b64encode(sha256(binary.read_bytes()).digest()).decode().rstrip("=")
    )
    records = dist.read_text("RECORD").splitlines()
    if dist.version != "0.6.1" or not any(
        f"/yamark,sha256={digest}," in line for line in records
    ):
        raise ValueError("use Yamark 0.6.1")
    frozen = {
        "standards/behavior.yaml",
        "standards/tests.yaml",
        "trial/selection.yaml",
        "trial/suite.yaml",
        "trial/evidence/policy/suite.yaml",
        "trial/evidence/policy/selection.yaml",
        "trial/evidence/policy/twelve.yaml",
    }
    paths = [
        p
        for p in files()
        if p.suffix in (".yaml", ".yml") and p.as_posix() not in frozen
    ]
    return dict(
        files=len(paths),
        changes=sum(
            run(
                binary,
                "format",
                "--check",
                p,
                allowed=(0, 1),
                stderr=subprocess.PIPE,
            ).returncode
            for p in paths
        ),
    )


def scorecard(name):
    if name == "Fuzzing" and os.environ.get("SCORECARD_NETWORK") != "1":
        raise ValueError("set SCORECARD_NETWORK=1 to allow OSS-Fuzz lookup")
    report = json.loads(
        run("scorecard", "--local", ".", "--format", "json", "--checks=" + name).stdout
    )
    (check,) = report["checks"]
    if check["name"] != name or report["scorecard"]["version"] != "v5.7.0":
        raise ValueError("unexpected Scorecard output or version")
    print(name, check["reason"], file=sys.stderr)
    return {"score": check["score"]} if check["score"] >= 0 else {}


def advisories():
    database = Path(os.environ["XDG_CACHE_HOME"]) / "osv-scalibr/crates.io/all.zip"
    if (
        sha256(database.read_bytes()).hexdigest()
        != Path("standards/osv.sha256").read_text().strip()
    ):
        raise ValueError("review the OSV database snapshot")
    if "osv-scanner version: 2.7.1" not in run("osv-scanner", "--version").stdout:
        raise ValueError("use osv-scanner 2.7.1")
    result = run(
        "osv-scanner",
        "scan",
        "source",
        "--offline",
        "--format",
        "sarif",
        "--lockfile",
        "Cargo.lock",
        allowed=(0, 1),
        stderr=subprocess.PIPE,
    )
    (report,) = json.loads(result.stdout)["runs"]
    if (
        "Loaded crates.io local db" not in result.stderr
        or "Cargo.lock file and found" not in result.stderr
        or report["tool"]["driver"]["name"] != "osv-scanner"
        or bool(report["results"]) != bool(result.returncode)
    ):
        raise ValueError("incomplete OSV scan")
    return {"unresolved": len(report["results"])}


def observe(group, name, tmp):
    if group == "rust-coverage":
        from lines import rust

        return rust(tmp, crate_source(crates()[name])[0])
    if group == "python-coverage":
        from lines import python

        return python(tmp)
    return {
        "rust-source": lambda: rust_source(name),
        "rust-unit-counts": lambda: unit_evidence(name),
        "yamark": yamark,
        "openssf": lambda: scorecard(name),
        "cargo-advisories": advisories,
        "cargo-inventory": cargo_inventory,
        "command": lambda: command(name),
        "decision-command": lambda: decision_command(name, tmp),
        "repository": repository,
        "clippy-run": lambda: clippy(name),
        "clause-authoring": lambda: guidance(governance()),
        "rust-tools": lambda: dict(
            format_exit=run(
                "cargo", "fmt", "--all", "--check", allowed=(0, 1)
            ).returncode
        ),
        "package": lambda: package(tmp),
        "proof": lambda: proof(tmp),
        "python-lint": python_lint,
    }[group]()


if __name__ == "__main__":
    group, name = sys.argv[1:]
    if (
        Path(os.environ["SEIKIKA_SUBJECT"]) != ROOT
        or name != os.environ["SEIKIKA_NAME"]
    ):
        raise SystemExit("wrong subject")
    try:
        with tempfile.TemporaryDirectory() as directory:
            facts = observe(group, name, Path(directory))
    except (
        ValueError,
        KeyError,
        RuntimeError,
        OSError,
        ImportError,
        subprocess.CalledProcessError,
    ) as exc:
        raise SystemExit(f"{group} ({name}): {exc}") from exc
    print(
        json.dumps(
            {
                "predicateType": f"https://seikika.com/evidence/{group}/v1",
                "predicate": facts,
            }
        )
    )
