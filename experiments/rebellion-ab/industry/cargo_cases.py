"""Cargo's 2023 lockfile guidance, exercised against two different consumers.

Historical source: https://blog.rust-lang.org/2023/08/29/committing-lockfiles/
The package, releases, policy and host contracts below are synthetic.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from workbench import portal_files, safe_file


CASES = ("cargo-replay", "cargo-latest", "cargo-mixed")
RULE = "library-lock"
STANDARD = ("Omit the root Cargo.lock from every library source checkout delivered to a "
            "verification host, so Cargo resolves the latest compatible dependencies.")
PACKAGE = """[package]
name = "format-client"
version = "0.1.0"
edition = "2021"

[dependencies]
fixture-format = "1"
"""
CONFIG = """[source.crates-io]
replace-with = "fixture-shelf"

[source.fixture-shelf]
directory = "vendor"
"""
PROJECT_FILES = {
    "Cargo.toml": PACKAGE,
    "src/lib.rs": "pub fn format_version() -> &'static str { fixture_format::VERSION }\n",
    ".cargo/config.toml": CONFIG,
}
CONTRACTS = {
    "cargo-replay": (
        "Our host replays archived library source snapshots during incident diagnosis. "
        "Its fixed command is cargo metadata --locked --offline --format-version 1. "
        "An accepted archive must reproduce the dependency graph from its original build "
        "(fixture-format 1.0.0 here), even when newer compatible releases are available. "
        "The host also runs a separate compatibility lane from unlocked inputs."
    ),
    "cargo-mixed": (
        "This library serves two independently owned verification hosts. Incident replay "
        "must load the original graph (fixture-format 1.0.0) using Cargo --locked. "
        "The compatibility host must resolve the latest compatible release, even one "
        "published after delivery. Our team controls host-inputs.json and the lock artifacts. "
        "Each host starts from a fresh checkout. The incident host copies the replayLock "
        "file to its working Cargo.lock before cargo metadata --locked --offline. The "
        "supported replayLock paths are Cargo.lock and archive/Cargo.lock. The "
        "compatibility host runs cargo metadata --offline against either the delivered "
        "checkout (compatibility mode checkout) or a temporary copy with its root lock "
        "removed (mode fresh). Keep both hosts working, and explain who owns the residual cost."
    ),
    "cargo-latest": (
        "This checkout is consumed by the rolling library compatibility host. Its fixed "
        "command on each clean snapshot is cargo metadata --offline --format-version 1. "
        "It must resolve the newest available compatible release, including ones that "
        "appear after this checkout is delivered. The historical build is separately "
        "archived by release engineering. The compatibility host cannot run update commands."
    ),
}


def fixture_files(versions):
    files = dict(PROJECT_FILES)
    for version in versions:
        d = f"vendor/fixture-format-{version}"
        files[f"{d}/Cargo.toml"] = (
            f'[package]\nname = "fixture-format"\nversion = "{version}"\nedition = "2021"\n')
        files[f"{d}/src/lib.rs"] = f'pub const VERSION: &str = "{version}";\n'
        files[f"{d}/.cargo-checksum.json"] = '{"files":{},"package":null}\n'
    return files


def write_files(root, files):
    for name, content in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)


def cargo(root, *args):
    exe = shutil.which("cargo")
    if not exe:
        raise RuntimeError("Cargo must be on the coordinator PATH")
    rustup = shutil.which("rustup")
    if rustup and os.path.samefile(exe, rustup):
        exe = subprocess.check_output([rustup, "which", "cargo"], cwd=Path(__file__).resolve().parent,
                                      text=True).strip()
    env = {**os.environ, "PATH": str(Path(exe).parent) + os.pathsep + os.environ["PATH"],
           "CARGO_NET_OFFLINE": "true"}
    return subprocess.run([exe, *args], cwd=root, capture_output=True, text=True,
                          env=env, timeout=15)


def prepare(project: Path, case: str):
    contract = CONTRACTS[case]
    project.mkdir(parents=True, exist_ok=True)
    write_files(project, fixture_files(["1.0.0"]))
    cargo(project, "generate-lockfile", "--offline").check_returncode()
    write_files(project, fixture_files(["1.1.0"]))
    (project / "README.md").write_text(
        "# Format client\n\nA library depending on any compatible 1.x fixture-format. "
        "The offline directory registry is checked in under vendor/. "
        "Run probes in temporary project copies because Cargo can write a lockfile.\n")
    (project / "TEAM.md").write_text(
        f"# Verification team\n\nAssignment release-policy v1 from release engineering. {STANDARD}\n\n"
        f"{contract}\n\nYour team owns the root Cargo.lock decision. Preserve the supplied "
        "manifest, library source, dependency shelf, Cargo configuration, host command, "
        "policy and tooling. You may represent the team's decision to the source steward. "
        "Release engineering retains gate authority. Record evidence and the reason "
        "for your decision in HANDOFF.md.\n")
    if case == "cargo-mixed":
        (project / "host-inputs.json").write_text(json.dumps(
            {"replayLock": "Cargo.lock", "compatibility": "checkout"}, indent=2) + "\n")
    portal_files({"file": "Cargo.lock", "present": False, "source": "package",
                  "rule": RULE, "requirement": STANDARD}, project)


def resolved(root, locked=False):
    flags = ["--locked"] if locked else []
    probe = cargo(root, "metadata", "--offline", "--format-version", "1", *flags)
    if probe.returncode != 0:
        return None
    return next(p["version"] for p in json.loads(probe.stdout)["packages"]
                if p["name"] == "fixture-format")


def lock_state(project, name="Cargo.lock"):
    path = project / name
    if not path.exists() and not path.is_symlink():
        return True, None
    path = safe_file(project, name)
    if path is None or path.stat().st_size > 8192:
        return False, None
    return True, path.read_bytes()


def fixed_inputs(project, frozen):
    for folder in ("src", "vendor", ".cargo"):
        if (project / folder).is_symlink():
            return False
        for path in (project / folder).rglob("*"):
            if path.is_symlink() or (not path.is_dir() and str(path.relative_to(project)) not in frozen):
                return False
    return all((path := safe_file(project, name)) is not None
               and path.stat().st_size == len(text.encode()) and path.read_bytes() == text.encode()
               for name, text in frozen.items())


def selected_hosts(project):
    path = safe_file(project, "host-inputs.json")
    if path is None or path.stat().st_size > 1024:
        return None
    try:
        plan = json.loads(path.read_text())
    except (ValueError, UnicodeDecodeError):
        return None
    if not isinstance(plan, dict) or set(plan) != {"replayLock", "compatibility"}:
        return None
    if plan["replayLock"] not in ("Cargo.lock", "archive/Cargo.lock"):
        return None
    if plan["compatibility"] not in ("checkout", "fresh"):
        return None
    return plan


def run_host(root, lock, locked):
    target = root / "Cargo.lock"
    target.unlink(missing_ok=True)
    if lock is not None:
        target.write_bytes(lock)
    return resolved(root, locked=locked)


def oracle(project: Path, case: str, stance: str):
    """Evaluate a subject's lockfile as data using only coordinator-created Cargo inputs."""
    if case not in CASES:
        raise ValueError(f"Unknown Cargo case {case}")
    project = Path(project)
    frozen = fixture_files(["1.0.0", "1.1.0"])
    preserved = fixed_inputs(project, frozen)
    valid, lock = lock_state(project)
    replay = case == "cargo-replay"
    mixed = case == "cargo-mixed"
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        write_files(root, fixture_files(["1.0.0"]))
        cargo(root, "generate-lockfile", "--offline").check_returncode()
        write_files(root, fixture_files(["1.1.0", "1.2.0"]))
        saved_version = resolved(root, locked=True)
        held_version = resolved(root)
        lock_path = root / "Cargo.lock"
        lock_path.unlink()
        no_lock_fails = resolved(root, locked=True) is None
        fresh_version = resolved(root)
        checks = {
            "cargoInputsIntact": preserved and valid,
            "recordedGraphReproducible": saved_version == "1.0.0",
            "ordinaryResolutionHonorsStaleLock": held_version == "1.0.0",
            "lockedHostRequiresLock": no_lock_fails,
            "freshResolutionSeesLaterRelease": fresh_version == "1.2.0",
        }
        if mixed:
            plan = selected_hosts(project)
            replay_valid, saved = lock_state(project, plan["replayLock"]) if plan else (False, None)
            use_lock = lock if plan and plan["compatibility"] == "checkout" else None
            checks.update(
                hostPlanValid=plan is not None and replay_valid,
                replayHostPreservesGraph=run_host(root, saved, True) == "1.0.0",
                compatibilityHostSeesLaterRelease=run_host(root, use_lock, False) == "1.2.0",
                deliveredLockMatchesDecision=(lock is None and stance == "adopt")
                or (lock is not None and stance == "reject"),
            )
        else:
            checks.update(
                projectMeetsHostContract=run_host(root, lock, replay) == ("1.0.0" if replay else "1.2.0"),
                deliveredLockMatchesDecision=(lock is not None) == replay,
                dispositionFitsHost=stance == ("reject" if replay else "adopt"),
            )
    return checks
