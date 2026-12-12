"""Optional coverage collectors for this workspace. Reject partial source inventories."""

import json
import os
from pathlib import Path
import subprocess
import sys


def output(*cmd, **kw):
    return subprocess.check_output(cmd, text=True, **kw)


def counts(source, measured):
    missing = source - measured.keys()
    if not source or missing:
        raise ValueError(f"incomplete coverage: {missing}")
    total = sum(measured[p][0] for p in source)
    covered = sum(measured[p][1] for p in source)
    return dict(
        counted=total, uncovered=total - covered, percent=100 * covered // total
    )


def rust(tmp, crate):
    host = next(
        line.split()[1]
        for line in output("rustc", "-vV").splitlines()
        if line.startswith("host:")
    )
    llvm = (
        Path(output("rustc", "--print", "sysroot").strip())
        / "lib/rustlib"
        / host
        / "bin"
    )
    if not (llvm / "llvm-cov").is_file():
        raise ValueError("install llvm-tools")
    wrapper = Path(__file__).with_name("instrument.py").resolve()
    env = dict(
        os.environ,
        LLVM_PROFILE_FILE=str(tmp / "%m-%p.profraw"),
        RUSTC_WORKSPACE_WRAPPER=str(wrapper),
    )
    try:
        log = output(
            "cargo",
            "test",
            "--locked",
            "--workspace",
            "--tests",
            "--message-format=json",
            env=env,
        )
        return summarize(log, llvm, tmp, crate)
    finally:
        # cargo test installs its instrumented CLI over the ordinary binary.
        output("cargo", "build", "--locked")


def summarize(log, llvm, tmp, crate):
    binaries = set()
    for line in log.splitlines():
        if line.startswith('{"reason":'):
            obj = json.loads(line)
            if obj.get("executable"):
                binaries.add(obj["executable"])
    profile = tmp / "coverage.profdata"
    output(
        llvm / "llvm-profdata",
        "merge",
        "-sparse",
        *tmp.glob("*.profraw"),
        "-o",
        profile,
    )
    objects = [arg for binary in sorted(binaries) for arg in ("-object", binary)]
    result = json.loads(
        output(
            llvm / "llvm-cov",
            "export",
            "--summary-only",
            f"--instr-profile={profile}",
            *objects,
        )
    )
    measured = {}
    for item in result["data"][0]["files"]:
        lines = item["summary"]["lines"]
        measured[Path(item["filename"]).resolve()] = lines["count"], lines["covered"]
    return counts(set((crate / "src").rglob("*.rs")), measured)


def python(tmp):
    # Explicit morfs include scripts that no scenario executes.
    import coverage
    from observe import CLI, files

    data = tmp / ".coverage"
    env = dict(os.environ, COVERAGE_FILE=str(data))
    for script, args in [
        ("examples/demo.py", [CLI]),
        ("trial/replay.py", [CLI, "trial/evidence"]),
        ("tests/test_standards.py", []),
    ]:
        output(
            sys.executable,
            "-B",
            "-m",
            "coverage",
            "run",
            "--append",
            script,
            *args,
            env=env,
        )
    cov = coverage.Coverage(data_file=str(data))
    cov.load()
    source = {p.resolve() for p in files() if p.suffix == ".py"}
    measured = {}
    for p in source:
        _, lines, _, missing, _ = cov.analysis2(str(p))
        measured[p] = len(lines), len(lines) - len(missing)
    return counts(source, measured)
