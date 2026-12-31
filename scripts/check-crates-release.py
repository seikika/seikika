#!/usr/bin/env python3
"""Check the packaged SDK and exercise Seikika installed from crates.io."""

import argparse
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
from urllib.request import Request, urlopen

REPO = Path(__file__).resolve().parents[1]
CLI = "seikika-cli"
SDK = "seikika-connect"
CONNECTOR_CONFIGS = {
    "git-files": {"org": "acme"},
    "github": {"org": "acme"},
    "gitlab": {"group": "acme"},
    "runner": {},
}
SCIM = "seikika-connector-scim"
BINARIES = [
    CLI,
    *(f"seikika-connector-{name}" for name in CONNECTOR_CONFIGS),
    SCIM,
]


def registry_entries():
    request = Request(
        "https://index.crates.io/se/ik/seikika-cli",
        headers={"User-Agent": "Seikika registry smoke (https://github.com/seikika/seikika)"},
    )
    with urlopen(request, timeout=30) as response:
        return [json.loads(line) for line in response]


def latest_version():
    versions = [
        item["vers"] for item in registry_entries()
        if not item["yanked"] and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", item["vers"])
    ]
    if not versions:
        raise SystemExit("crates.io has no stable, non-yanked seikika-cli release")
    return max(versions, key=lambda version: tuple(map(int, version.split("."))))


def registry_source(version):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit(f"Expected a stable CLI version, got {version}")
    entry = next((entry for entry in registry_entries() if entry["vers"] == version), None)
    if entry is None or entry["yanked"]:
        raise SystemExit(f"{CLI} {version} is absent or yanked")
    crate = f"{CLI}-{version}"
    with urlopen(f"https://static.crates.io/crates/{CLI}/{crate}.crate", timeout=30) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != entry["cksum"]:
        raise SystemExit(f"Registry checksum mismatch for {crate}")
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as archive:
        with archive.extractfile(f"{crate}/.cargo_vcs_info.json") as metadata:
            commit = json.load(metadata)["git"]["sha1"]
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise SystemExit(f"Invalid Cargo source revision for {crate}")
    return commit


def cargo_env(source_root=REPO):
    env = os.environ.copy()
    env.pop("CARGO_REGISTRY_TOKEN", None)
    with (source_root / "rust-toolchain.toml").open("rb") as manifest:
        env.setdefault("RUSTUP_TOOLCHAIN", tomllib.load(manifest)["toolchain"]["channel"])
    env.update(CARGO_PROFILE_DEV_DEBUG="0", CARGO_INCREMENTAL="0")
    return env


def copy_scaffold(destination, version):
    consumer = destination / "consumer"
    scaffold = REPO / "examples/connector-scaffold"
    shutil.copytree(scaffold / "src", consumer / "src")
    manifest = (scaffold / "Cargo.toml").read_text(encoding="utf-8")
    # The scaffold names the released SDK from crates.io. Keep that dependency as
    # the author copies it and only pin it to the version under release, so the
    # [patch.crates-io] block the caller appends resolves it from the archive.
    manifest, replacements = re.subn(
        r'(?m)^seikika-connect = "[^"]*"$', f'seikika-connect = "={version}"', manifest
    )
    if replacements != 1:
        raise SystemExit("Expected one seikika-connect version dependency in the connector scaffold")
    return consumer, manifest


def check_packaged_sdk(archives, work):
    with (REPO / "Cargo.toml").open("rb") as manifest:
        version = tomllib.load(manifest)["workspace"]["package"]["version"]
    packages = [SDK, "seikika-connect-core", "seikika-model", "seikika-expr"]
    for package in packages:
        with tarfile.open(archives / f"{package}-{version}.crate") as archive:
            archive.extractall(work, filter="data")

    # Resolve the SDK, and its unpublished lockstep dependencies, from the
    # normalized archives rather than crates.io.
    consumer, manifest = copy_scaffold(work, version)
    manifest += "\n[patch.crates-io]\n"
    for package in packages:
        manifest += f'{package} = {{ path = "../{package}-{version}" }}\n'
    (consumer / "Cargo.toml").write_text(manifest, encoding="utf-8")
    subprocess.run(["cargo", "check"], cwd=consumer, env=cargo_env(), check=True)


def ships_tokei(source_root):
    manifest = source_root / "crates/seikika-connector-tokei/Cargo.toml"
    if not manifest.is_file():
        return False
    with manifest.open("rb") as stream:
        publish = tomllib.load(stream)["package"].get("publish", True)
    if publish == {"workspace": True}:
        with (source_root / "Cargo.toml").open("rb") as stream:
            publish = tomllib.load(stream)["workspace"]["package"]["publish"]
    return "crates-io" in publish if isinstance(publish, list) else publish is True


def groups(has_tokei, legacy=False):
    # Keep the CLI with the connectors it drives. Other processes are
    # independent and can start from a separate, equally cold Cargo home.
    portal = [CLI]
    if legacy:
        portal.append("seikika-connector-workspace")
    else:
        portal.extend(["seikika-connector-runner", "seikika-facts"])
    if has_tokei:
        portal.append("seikika-connector-tokei")
    independent = [name for name in BINARIES if name not in portal]
    return {"portal": portal, "cli": portal[:1], "tools": portal[1:],
            "stdio": [name for name in independent if name != SCIM], "scim": [SCIM],
            "independent": independent, "all": portal + independent}


def smoke_registry(version, resolution, full, work, source_root, group, stage=None):
    if (group in ("cli", "tools")) != (stage is not None):
        raise SystemExit("Only the two Windows build jobs can stage a partial install")
    if full and group != "all":
        raise SystemExit("The full Linux integration suite needs every binary")
    env = cargo_env(source_root)
    env.update(CARGO_HOME=str(work / "cargo"), CARGO_TARGET_DIR=str(work / "target"))
    install = work / "install"
    command = [
        "cargo", "install", "--registry", "crates-io",
        "--version", f"={version}", "--root", str(install),
    ]
    # The standard Windows install uses an optimized binary. A debug build can
    # exhaust the executable's main-thread stack before argument parsing.
    if os.name != "nt":
        command.append("--debug")
    if resolution == "locked":
        command.append("--locked")
    has_tokei = ships_tokei(source_root)
    legacy = (source_root / "crates/seikika-connector-workspace/Cargo.toml").exists()
    binaries = groups(has_tokei, legacy)[group]
    subprocess.run([*command, *binaries], cwd=work, env=env, check=True)

    suffix = ".exe" if os.name == "nt" else ""
    bin_dir = install / "bin"
    if stage is not None:
        # Each job exports only the executables in its independent temporary install.
        expected = {("seikika" if name == CLI else name) + suffix for name in binaries}
        if expected != {path.name for path in bin_dir.iterdir()}:
            raise SystemExit("Unexpected set of installed executables")
        shutil.copytree(bin_dir, stage)
        return
    # The portal group includes the runner. Check its registration before conformance.
    check_registrations(version, bin_dir, suffix, work, env, binaries)
    if group in ("portal", "all"):
        exercise_portal(version, bin_dir, work, source_root, full, env)


def check_installed_sql(cli, version, work):
    # The registry job also tests historical releases without this command.
    if tuple(map(int, version.split(".")[:2])) < (0, 22):
        return
    for decision, expected, status in [(1, "pass", 0), (0, "fail", 1)]:
        query = f"SELECT 'probe' AS subject, {decision} AS passed"
        result = subprocess.run(
            [cli, "sql", "--budget", "0", "--standard", "installed", query],
            cwd=work, text=True, stdout=subprocess.PIPE, timeout=30,
        )
        if result.returncode != status:
            raise SystemExit(f"Expected SQL {expected} exit {status}, got {result.returncode}")
        doc = json.loads(result.stdout)
        row = {"subject": "probe", "standard": "installed", "passed": decision, "outcome": expected}
        if doc["rows"] != [row] or doc["incomplete"] is not False or doc["http_reads"] != 0:
            raise SystemExit(f"Installed SQL check reported an unexpected {expected} result")


def exercise_portal(version, bin_dir, work, source_root, full, env):
    suffix = ".exe" if os.name == "nt" else ""
    has_tokei = ships_tokei(source_root)
    legacy = (source_root / "crates/seikika-connector-workspace/Cargo.toml").exists()
    for name in groups(has_tokei, legacy)["portal"]:
        if not (bin_dir / (("seikika" if name == CLI else name) + suffix)).is_file():
            raise SystemExit(f"Missing portal binary for {name}")
    cli = bin_dir / f"seikika{suffix}"
    starter = source_root / "examples/repo-portal-starter"
    reference = source_root / "examples/reference-portal"
    installed = subprocess.check_output([cli, "--version"], cwd=work, text=True).strip()
    if installed != f"seikika {version}":
        raise SystemExit(f"Expected seikika {version}, got {installed}")
    print(installed, flush=True)
    check_installed_sql(cli, version, work)
    subprocess.run([cli, "validate", reference], cwd=work, check=True)

    fixture = work / "repo-fixture"
    fixture.mkdir()
    (fixture / "README.md").write_text("# Registry smoke fixture\n", encoding="utf-8")
    (fixture / "main.rs").write_text("fn main() {}\n", encoding="utf-8")
    if has_tokei:
        report = subprocess.check_output(
            [cli, "connector", "drive", "--kinds", "language",
             "--config", json.dumps({"root": str(fixture)}),
             "--", bin_dir / f"seikika-connector-tokei{suffix}"],
            cwd=work, text=True, timeout=30,
        )
        records = map(json.loads, report.splitlines())
        if not any(
            record["kind"] == "language" and record["externalId"] == "language:rust"
            and record["data"]["files"] == 1
            for record in records
        ):
            raise SystemExit("tokei did not count the installed Rust fixture")
    subprocess.run(
        [cli, "connector", "test", "--name", "workspace", "--portal", starter,
         "--config", json.dumps({"root": str(fixture)}),
         "--", bin_dir / f"seikika-connector-{'workspace' if legacy else 'runner'}{suffix}"],
        cwd=work, check=True, timeout=60,
    )
    if full:
        subprocess.run([cli, "test", reference], cwd=work, env=env, check=True, timeout=120)
        subprocess.run(
            ["bash", REPO / "scripts/m4-connectors-smoke.sh"],
            env={**env, "T": str(bin_dir), "SEIKIKA_STATE_DIR": str(work / "state"),
                 "SEIKIKA_REFERENCE_PORTAL": str(reference)},
            check=True, timeout=180,
        )


def check_registrations(version, bin_dir, suffix, work, env, binaries):
    for name, config in CONNECTOR_CONFIGS.items():
        if f"seikika-connector-{name}" not in binaries:
            continue
        result = subprocess.run(
            [bin_dir / f"seikika-connector-{name}{suffix}"], input="",
            cwd=work, env={**env, "SEIKIKA_CONNECTOR_CONFIG": json.dumps(config)},
            text=True, capture_output=True, check=True, timeout=30,
        )
        registration = json.loads(result.stdout)
        if (registration.get("type"), registration.get("connector"), registration.get("version")) != (
            "register", name, version
        ):
            raise SystemExit(f"Unexpected {name} registration: {registration}")
        print(f"{name}: registered over stdio", flush=True)

    if SCIM not in binaries:
        return
    # SCIM has a separate HTTP entry point and requires a server URL.
    result = subprocess.run(
        [bin_dir / f"seikika-connector-scim{suffix}"], cwd=work,
        text=True, capture_output=True, timeout=30,
    )
    if result.returncode != 2 or "usage: seikika-connector-scim --seikika" not in result.stderr:
        raise SystemExit(f"SCIM did not start and print usage: {result.stderr}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("latest", help="print the latest non-yanked stable CLI version")
    source = commands.add_parser("source", help="print the checksum-verified CLI source commit")
    source.add_argument("version")
    sdk = commands.add_parser("sdk", help="compile the scaffold with packaged SDK archives")
    sdk.add_argument("archives", type=Path)
    smoke = commands.add_parser("install", help="install and exercise one public version")
    smoke.add_argument("version")
    smoke.add_argument("--resolution", choices=("locked", "fresh"), default="locked")
    smoke.add_argument("--group", choices=tuple(groups(True)), default="all")
    smoke.add_argument("--stage", type=Path, help="export a partial Windows install for the portal job")
    portal = commands.add_parser("portal", help="exercise both Windows installs together")
    portal.add_argument("version")
    portal.add_argument("bin_dir", type=Path)
    smoke.add_argument("--full", action="store_true", help="run the Linux integration tests")
    smoke.add_argument("--source-root", type=Path, default=REPO,
                       help="source checkout for this version's toolchain and fixtures")
    args = parser.parse_args()
    if args.command == "latest":
        print(latest_version())
        return
    if args.command == "source":
        print(registry_source(args.version))
        return

    with tempfile.TemporaryDirectory(prefix="seikika-crates-") as temp:
        work = Path(temp)
        if args.command == "sdk":
            check_packaged_sdk(args.archives, work)
        elif args.command == "portal":
            exercise_portal(args.version, args.bin_dir.resolve(), work, Path.cwd(), False, cargo_env(Path.cwd()))
        else:
            smoke_registry(args.version, args.resolution, args.full, work, args.source_root.resolve(),
                           args.group, args.stage)


if __name__ == "__main__":
    main()
