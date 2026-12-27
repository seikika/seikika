#!/usr/bin/env python3
"""Run llvm-cov on each measured crate's tests and emit one record per crate.

`cargo test` with `-C instrument-coverage` and `llvm-cov export -format=lcov`
still run on their own. This script is the fitting that sums that LCOV onto
each crate in `CRATES`, counting only lines under that crate's own `src/`.
`llvm-cov` comes from the `llvm-tools` rustup component pinned in
`rust-toolchain.toml` (Rust 1.97.0).

A crate is listed only when its tests need no Postgres, OpenFGA, network or
tool on PATH, so a laptop and CI count the same lines. Pass crate names to
measure only those: `python3 scripts/rust_coverage.py seikika-model`.
Pass --lcov-dir NEW_DIRECTORY to keep the native traces of the full run.
When the ratchet says a crate's `lines-covered` evidence grew, list only the
uncovered lines your branch added, with their source:
`python3 scripts/rust_coverage.py --new origin/main seikika-model`.

Outside CI, a full run prints the records of the last one again while nothing that the
tests may read has changed (see UNREAD). `--fresh` measures anyway.
"""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

from line_coverage import added_lines, coverage_records, new_uncovered, rust_sources

ROOT = Path(__file__).resolve().parents[1]

# The one place to add a crate: its name and the `cargo test` arguments that
# select its tests. Doc tests are not instrumented on stable Rust.
CRATES: dict[str, tuple[str, ...]] = {
    # Remote secret backends (reqwest, wiremock) are not in this job.
    "seikika-secrets": ("--lib", "--no-default-features"),
    "seikika-expr": ("--tests",),
    "seikika-model": ("--tests",),
    "seikika-derive": ("--tests",),
    "seikika-connect-core": ("--tests",),
    "seikika-org": ("--tests",),
}


# What the tests of CRATES never open, by a system call trace of each suite. Every other path counts
# as read, so a new directory costs a run and cannot leave old records in use. Trace a crate that you
# add to CRATES too: strace -f -e trace=file cargo test -p CRATE
UNREAD = (
    ".changeset", ".github", ".seikika", "docs/decisions", "docs/research-log",
    "experiments", "plugins", "scripts", "tests",
)

# Variables that change the build or what the tests do, and those the portal sets for each job.
SETTINGS = ("AWS_", "AZURE_", "CARGO", "CLOUDSDK_", "GOOGLE_", "LLVM_", "PROBE", "PROPTEST_", "RUST",
            "SCALE_", "SEIKIKA_", "VAULT_")
PER_JOB = {"SEIKIKA_CONNECTOR_CONFIG", "SEIKIKA_CONNECTOR_PROTOCOL", "SEIKIKA_CONNECTORS_DIR"}


def inputs(env: dict[str, str]) -> str | None:
    """A hash of what decides the records: the files the tests may read, as they are in the working
    tree, this script, the compiler and the settings of both. None when that cannot be told."""
    # An index and objects of their own, so the caller's index and repository stay as they are.
    with tempfile.TemporaryDirectory(prefix="seikika-rust-cov-") as tmp:
        try:
            def git(*args: str, **extra: str) -> str:
                return subprocess.run(["git", "-c", "core.splitIndex=false", *args], cwd=ROOT, env=env | extra, check=True,
                                      capture_output=True, text=True).stdout

            # Git does not look at files with these marks: assume-unchanged and skip-worktree.
            if any(line[0].islower() or line[0] == "S" for line in git("ls-files", "-v").splitlines()):
                return None
            objects = git("rev-parse", "--path-format=absolute", "--git-path", "objects").strip()
            own = {"GIT_INDEX_FILE": f"{tmp}/index", "GIT_OBJECT_DIRECTORY": tmp,
                   "GIT_ALTERNATE_OBJECT_DIRECTORIES": objects}
            index = git("rev-parse", "--path-format=absolute", "--git-path", "index").strip()
            shutil.copy2(index, own["GIT_INDEX_FILE"])
            git("add", "--all", "--", ":/", *[f":(top,exclude){path}" for path in UNREAD], **own)
            listed = git("ls-files", "--stage", "--", ":/",
                         *[f":(top,exclude){path}" for path in UNREAD], **own)
            compiler = subprocess.run(["rustc", "-vV"], cwd=ROOT, env=env, check=True,
                                      capture_output=True, text=True).stdout
            scripts = [(ROOT / "scripts" / name).read_text()
                       for name in ("rust_coverage.py", "line_coverage.py")]
        except (OSError, subprocess.CalledProcessError):
            return None
    home = Path(env.get("CARGO_HOME") or Path.home() / ".cargo")
    folders = [home, *(folder / ".cargo" for folder in ROOT.parents)]
    configs = [path.read_text() for folder in folders for name in ("config.toml", "config")
               if (path := folder / name).is_file()]
    settings = sorted((name, value) for name, value in env.items()
                      if name.startswith(SETTINGS) and name not in PER_JOB)
    return sha256(json.dumps([listed, compiler, settings, configs, scripts]).encode()).hexdigest()


def reused_marker() -> Path:
    """Touched when records are used again, for scripts/check-generated.sh: the report hides what a
    job says. In the checkout's own target, which another worktree does not touch."""
    marker = ROOT / "target" / "rust-coverage-reused"
    marker.parent.mkdir(exist_ok=True)
    return marker


def kept(path: Path, key: str | None) -> list[str] | None:
    """The lines a run with the same inputs printed."""
    try:
        last = json.loads(path.read_text())
        crates = [json.loads(line)["data"] for line in last["lines"]]
        whole = [crate["name"] for crate in crates if "linePercent" in crate] == list(CRATES)
        return last["lines"] if key and last["inputs"] == key and whole else None
    except (OSError, ValueError, KeyError, TypeError):
        return None


def llvm_tool(name: str) -> Path:
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    verbose = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(
        line.split(":", 1)[1].strip()
        for line in verbose.splitlines()
        if line.startswith("host:")
    )
    path = Path(sysroot) / "lib" / "rustlib" / host / "bin" / name
    if not path.is_file():
        raise SystemExit(
            f"{name} is not installed. rust-toolchain.toml pins the llvm-tools "
            "component, which provides it next to rustc."
        )
    return path


def test_executables(messages: str) -> list[str]:
    """The test binaries in `cargo test --no-run --message-format=json` output.

    `json-render-diagnostics` writes the same messages, with compiler errors
    rendered on stderr instead.
    """
    out: list[str] = []
    for line in messages.splitlines():
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if (
            message.get("reason") == "compiler-artifact"
            and message.get("profile", {}).get("test")
            and message.get("executable")
            and message["executable"] not in out
        ):
            out.append(message["executable"])
    return out


def run(argv: list[str], env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(argv, env=env, capture_output=True, text=True)


def report_profile_storage(profiles: Path, target: Path) -> None:
    """A full disk can truncate raw profiles. Report both filesystems at failure time."""
    for label, path in (("LLVM profiles", profiles), ("Cargo coverage target", target)):
        try:
            free = shutil.disk_usage(path).free
        except OSError as error:
            print(f"rust-coverage: {label}: cannot measure free space at {path}: {error}", file=sys.stderr)
        else:
            print(f"rust-coverage: {label}: {free // 1024**2} MiB free at {path}", file=sys.stderr)
    print(
        "rust-coverage: a full disk can truncate profiles. Inspect stale Cargo outputs with "
        f"python3 scripts/clean-target.py --dry-run {shlex.quote(str(target.parent))}",
        file=sys.stderr,
    )


def report_missing_sources(name: str, lcov: str, target: Path) -> None:
    crate = f"crates/{name}/src"
    sources = sorted({line[3:] for line in lcov.splitlines() if line.startswith("SF:")})
    package_sources = [source for source in sources if f"/{crate}/" in source.replace("\\", "/")]
    print(f"llvm-cov reported no {name} sources under {ROOT / crate}", file=sys.stderr)
    for source in (package_sources or sources)[:5]:
        print(f"  source from coverage binary: {source}", file=sys.stderr)
    if package_sources:
        print(
            "If these paths point to another worktree, wait for any shared coverage run to finish, then run "
            f"cargo clean -p {name} --target-dir {shlex.quote(str(target))} and rerun coverage.",
            file=sys.stderr,
        )


def measure(
    name: str, args: tuple[str, ...], env: dict[str, str], tmp: Path, dest: Path | None = None,
) -> list[dict] | int:
    """Run one crate's tests instrumented; its records, or a failing exit code."""
    profiles = tmp / name
    profiles.mkdir()
    env = dict(env, LLVM_PROFILE_FILE=str(profiles / "seikika-%p-%m.profraw"))
    cargo = ["cargo", "test", "--locked", "-p", name, *args, "--color", "never"]
    built = run([*cargo, "--no-run", "--message-format=json-render-diagnostics"], env)
    tests = run(cargo, env) if built.returncode == 0 else built
    if tests.returncode != 0:
        sys.stderr.write(tests.stdout)
        sys.stderr.write(tests.stderr)
        return tests.returncode
    binaries = test_executables(built.stdout)
    profraw = sorted(profiles.glob("*.profraw"))
    if not binaries or not profraw:
        print(f"llvm-cov produced no profile data for {name}", file=sys.stderr)
        return 1
    profdata = profiles / "coverage.profdata"
    merged = run([
        str(llvm_tool("llvm-profdata")), "merge", "-sparse",
        *[str(path) for path in profraw], "-o", str(profdata),
    ])
    if merged.returncode != 0:
        sys.stderr.write(merged.stderr)
        report_profile_storage(profiles, Path(env["CARGO_TARGET_DIR"]))
        return merged.returncode or 1
    objects = [arg for binary in binaries[1:] for arg in ("-object", binary)]
    exported = run([
        str(llvm_tool("llvm-cov")), "export", "-format=lcov",
        f"-instr-profile={profdata}", binaries[0], *objects,
    ])
    if exported.returncode != 0:
        sys.stderr.write(exported.stderr)
        return exported.returncode or 1
    if dest:
        (dest / f"{name}.lcov").write_text(exported.stdout)
    path = f"crates/{name}"
    records = coverage_records(
        exported.stdout,
        tool="llvm-cov",
        root=str(ROOT),
        keep=rust_sources(path),
        package={"name": name, "path": path},
    )
    if not records:
        report_missing_sources(name, exported.stdout, Path(env["CARGO_TARGET_DIR"]))
        return 1
    return records


def coverage_target_dir(env: dict[str, str]) -> Path:
    """Where the instrumented build goes: `coverage/` under the caller's CARGO_TARGET_DIR, so
    worktrees that share a target directory share one instrumented build too (#499), or under
    this checkout's target/."""
    shared = env.get("CARGO_TARGET_DIR")
    return Path(shared) / "coverage" if shared else ROOT / "target" / "coverage"


def main(names: list[str], keep: bool = False) -> int:
    dest = added = None
    fresh_run = names[:1] == ["--fresh"]
    if fresh_run:
        names = names[1:]
    if names[:1] == ["--new"]:
        if len(names) < 2:
            print("usage: rust_coverage.py --new BASE [CRATE]...", file=sys.stderr)
            return 2
        try:
            added = added_lines(names[1], ROOT)
        except subprocess.CalledProcessError:
            return 2  # Git has said why.
        names = names[2:]
    if names[:1] == ["--lcov-dir"]:
        if len(names) != 2:
            print("usage: rust_coverage.py --lcov-dir NEW_DIRECTORY", file=sys.stderr)
            return 2
        dest = Path(names[1]).resolve()
        if dest.is_relative_to(ROOT):
            print("keep native coverage outside the measured checkout", file=sys.stderr)
            return 2
        try:
            dest.mkdir(mode=0o700)
        except OSError as error:
            print(error, file=sys.stderr)
            return 2
        names = []
    unknown = [name for name in names if name not in CRATES]
    if unknown:
        print(f"not in CRATES: {', '.join(unknown)}", file=sys.stderr)
        return 2
    os.chdir(ROOT)
    env = os.environ.copy()
    flags = env.get("RUSTFLAGS", "")
    if "-C instrument-coverage" not in flags:
        env["RUSTFLAGS"] = (flags + " -C instrument-coverage").strip()
    env["CARGO_TARGET_DIR"] = str(coverage_target_dir(env))
    # Only the command keeps records: a test that calls this must not leave made-up ones. CI's verdict
    # is the one that counts, so it always measures.
    whole = keep and not (names or dest or added is not None or env.get("CI"))
    records_file = Path(env["CARGO_TARGET_DIR"]) / "records.json"
    key = inputs(env) if whole else None
    if not fresh_run and (lines := kept(records_file, key)):
        print("rust-coverage: nothing the tests read has changed since the last run, so these are its "
              "records; --fresh measures again", file=sys.stderr)
        print(*lines, sep="\n")
        reused_marker().touch()
        return 0
    printed = []
    with tempfile.TemporaryDirectory(prefix="seikika-rust-cov-") as tmp:
        # Cargo serializes builds sharing the target directory. One crate can
        # run tests or export LLVM data while the next builds. Keep raw profiles
        # separate and publish in roster order, even when the second finishes first.
        def collect(name):
            started = time.monotonic()
            records = measure(name, CRATES[name], env, Path(tmp), dest)
            return name, records, round((time.monotonic() - started) * 1000), time.time()

        with ThreadPoolExecutor(max_workers=2) as pool:
            for name, records, elapsed, observed in pool.map(collect, dict.fromkeys(names) or CRATES):
                if dest:
                    print(json.dumps({"event": "execution", "connector": "rust-coverage", "crate": name,
                                      "elapsedMs": elapsed,
                                      "exit": records if isinstance(records, int) else 0}), file=sys.stderr)
                if isinstance(records, int):
                    return records
                if len(records) != 1 or records[0].get("name") != name:
                    print(f"expected one coverage record for {name}", file=sys.stderr)
                    return 1
                if added is not None:
                    fresh = new_uncovered(records[0]["uncoveredLines"], added, ROOT)
                    print(f"{name}: {len(fresh)} new uncovered line(s)", *fresh, sep="\n  ", flush=True)
                    continue
                row = {
                    "type": "record",
                    "kind": "crate-coverage",
                    "externalId": f"crate:{name}",
                    "data": records[0],
                }
                if dest:
                    row["observed_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(observed))
                printed.append(json.dumps(row))
                print(printed[-1], flush=True)
    # A file edited while the tests ran belongs to neither state.
    if key and inputs(env) == key:
        whole_file = records_file.with_name(f"records-{os.getpid()}.json")
        try:
            whole_file.write_text(json.dumps({"inputs": key, "lines": printed}))
            whole_file.replace(records_file)
        except OSError as error:
            print(f"rust-coverage: the next run measures again, because these records could not be kept: {error}",
                  file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], keep=True))
