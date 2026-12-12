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
    return dict(
        unbounded=unbounded,
        git_sources=git,
        unlocked=len(direct - versions.keys()),
        multiple_versions=sum(versions[k] > 1 for k in direct),
        not_inherited=sum(
            not all(v.values()) for v in inherited.values() if len(v) > 1
        ),
        cycles=sum(cyclic(n, set()) for n in graph),
        core_runtime_edges=runtime,
        private_imports=private,
    )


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


def command(name):
    help_text = run(CLI, name, "--help").stdout
    arguments = [
        s.strip() for s in help_text.splitlines() if s.lstrip().startswith(("-", "<"))
    ]
    if not arguments or "Usage: " not in help_text:
        raise ValueError("unrecognized help")
    tests = Path("tests/cli.rs").read_text() + Path("examples/demo.py").read_text()
    return dict(
        help_chars=len(help_text.splitlines()[0]),
        undocumented_args=sum(not re.search(r"\s{2,}\S", s) for s in arguments),
        json_option="--json " in help_text,
        documented=f'"$s" {name} ' in Path("README.md").read_text(),
        exercised=f'"{name}"' in tests,
    )


def repository():
    paths = files()
    docs = [p for p in paths if p.suffix == ".md" and ".opencodereview" not in p.parts]
    links = missing = unchecked = 0
    for p in docs:
        text = p.read_text()
        missing += not text.startswith("# ")
        for dest in re.findall(r"\]\(([^)#\s]+)", text):
            if not re.match("[a-z]+:", dest):
                target = (p.parent / dest).resolve()
                if not target.is_relative_to(ROOT) or not target.exists():
                    print(f"broken link: {p} -> {dest}", file=sys.stderr)
                    links += 1
        if p.parts[0] in {"trial", "examples"} and p.name == "README.md":
            unchecked += not (
                re.search(r"make (replay|demo)", text) and "](../README.md)" in text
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
    allowed = {
        ".rs",
        ".py",
        ".md",
        ".toml",
        ".yaml",
        ".yml",
        ".json",
        ".tsv",
        ".lock",
        ".sha256",
        ".txt",
    }
    extra = [
        p
        for p in paths
        if p.suffix not in allowed
        and p.as_posix()
        not in {".gitignore", ".github/CODEOWNERS", "LICENSE-MIT", "Makefile"}
    ]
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
        test_command="make check" in guidance,
        agent_lines=len(guidance.splitlines()),
        hidden_controls=len(
            re.findall("[\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]", guidance)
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
        missing_tasks=sum(not re.search(f"^{t}:", make, re.M) for t in tasks),
        missing_task_docs=sum(f"make {t}" not in readme for t in tasks),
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


def authoring():
    clauses = governance()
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
        "yamark": yamark,
        "openssf": lambda: scorecard(name),
        "cargo-advisories": advisories,
        "cargo-inventory": cargo_inventory,
        "command": lambda: command(name),
        "decision-command": lambda: command(name),
        "repository": repository,
        "clippy-run": lambda: clippy(name),
        "clause-authoring": authoring,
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
