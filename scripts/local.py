"""Run a pinned Seikika release locally. CI and generated artifacts use source builds."""

import hashlib
import io
import json
import os
import platform
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PINS = tomllib.loads((ROOT / "mise.toml").read_text())["vars"]
VERSION = PINS["seikika_release"]
SUFFIX = ".exe" if os.name == "nt" else ""
TOOLS = (
    "seikika",
    "seikika-facts",
    "seikika-meta-signals",
    "seikika-connector-runner",
    "seikika-connector-federation",
    "seikika-connector-assessments",
    "seikika-connector-tokei",
)
SKIP = PINS["local_skip"]
COMMIT = PINS["seikika_commit"]
MAINTAINER = "seikika-connector-maintainer" + SUFFIX
WORKFLOW = ".github/workflows/maintainer-connector.yml"


def github(path):
    return subprocess.check_output(
        [
            "gh",
            "api",
            "--hostname",
            "github.com",
            f"repos/seikika/seikika/actions/{path}",
        ]
    )


def artifact_name():
    system = {"Darwin": "macOS"}.get(platform.system(), platform.system())
    arch = {"x86_64": "X64", "amd64": "X64", "aarch64": "ARM64", "arm64": "ARM64"}
    return f"maintainer-{COMMIT}-{system}-{arch[platform.machine().lower()]}"


def fetch_maintainer(name):
    # Anyone can upload a same-named artifact from a PR. Only use our protected
    # branch's workflow, then verify the exact zip bytes against GitHub's digest.
    items = json.loads(github(f"artifacts?name={name}&per_page=100"))["artifacts"]
    for item in items:
        if item["expired"] or item["name"] != name:
            continue
        run = json.loads(github(f"runs/{item['workflow_run']['id']}"))
        if (
            run["head_branch"] != "main"
            or run["path"] != WORKFLOW
            or run["event"] not in {"push", "schedule", "workflow_dispatch"}
            or run["head_repository"]["full_name"] != "seikika/seikika"
        ):
            continue
        archive = github(f"artifacts/{item['id']}/zip")
        if item.get("digest") != "sha256:" + hashlib.sha256(archive).hexdigest():
            raise SystemExit(f"Checksum mismatch for {name}")
        with zipfile.ZipFile(io.BytesIO(archive)) as bundle:
            if bundle.namelist() != [MAINTAINER]:
                raise SystemExit(f"Unexpected contents in {name}")
            return bundle.read(MAINTAINER)
    raise SystemExit(
        f"No trusted {name} artifact. Check the Maintainer connector workflow on main."
    )


def install_maintainer(folder):
    name = artifact_name()
    binary = folder / MAINTAINER
    marker = folder / "maintainer.sha256"
    if marker.is_file() and binary.is_file() and os.access(binary, os.X_OK):
        if (
            marker.read_text()
            == name + " " + hashlib.sha256(binary.read_bytes()).hexdigest()
        ):
            return
    try:
        data = fetch_maintainer(name)
    except (OSError, subprocess.CalledProcessError, zipfile.BadZipFile) as exc:
        raise SystemExit(
            f"Could not fetch {name}. Check gh auth status and Actions read access: {exc}"
        ) from exc
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        staged = Path(tmp) / MAINTAINER
        staged.write_bytes(data)
        staged.chmod(0o755)
        staged.replace(binary)
        stamp = Path(tmp) / marker.name
        stamp.write_text(name + " " + hashlib.sha256(data).hexdigest())
        stamp.replace(marker)


def verify(folder):
    repair = f"Move {folder} aside, then run" if folder.exists() else "Run"
    hint = f"{repair} python3 scripts/local.py setup."
    missing = [
        name
        for name in TOOLS
        if not (folder / (name + SUFFIX)).is_file()
        or not os.access(folder / (name + SUFFIX), os.X_OK)
    ]
    if missing:
        raise SystemExit(f"{folder} lacks {', '.join(missing)}. {hint}")
    actual = subprocess.check_output(
        [folder / ("seikika" + SUFFIX), "--version"], text=True
    ).strip()
    if actual != f"seikika {VERSION}":
        raise SystemExit(
            f"Expected seikika {VERSION}, found {actual} in {folder}. {hint}"
        )


def setup(folder):
    if not folder.exists():
        folder.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=folder.parent) as temp:
            staged = Path(temp) / "bin"
            env = dict(
                os.environ,
                SEIKIKA_BIN=str(staged),
                SEIKIKA_VERSION=VERSION,
                SEIKIKA_REPO="seikika/seikika",
            )
            subprocess.run(
                ["bash", ROOT / "scripts/install-release.sh"],
                env=env,
                check=True,
                stdout=subprocess.DEVNULL,
            )
            verify(staged)
            staged.rename(folder)
        print(
            f"Installed Seikika {VERSION} and connectors in {folder}", file=sys.stderr
        )
    else:
        verify(folder)


def internal_portal(value):
    path = (ROOT / value).resolve()
    portal = ROOT / ".seikika"
    return path in (portal, portal / "seikika.yaml")


def main(args):
    folder = ROOT / "target" / "local" / VERSION
    if args in (["setup"], ["setup-maintainer"]):
        setup(folder)
        if args == ["setup-maintainer"]:
            install_maintainer(folder)
        return 0
    source = args[:1] == ["--source"]
    if source:
        folder = ROOT / "target/debug"
        args = args[1:]
        if not (folder / ("seikika" + SUFFIX)).is_file():
            raise SystemExit("Run mise run build first.")
    else:
        verify(folder)
    env = dict(
        os.environ,
        SEIKIKA_BIN_DIR=str(folder),
        SEIKIKA_CONNECTORS_DIR=str(folder),
        PATH=str(folder) + os.pathsep + os.environ["PATH"],
    )
    env.pop("SEIKIKA_LOCAL_OCR_DIR", None)
    cli = folder / ("seikika" + SUFFIX)
    if args in ([], ["quick"]):
        if subprocess.call([cli, "validate", ".seikika"], cwd=ROOT, env=env):
            raise SystemExit(
                "Check the manifest. For unreleased features, build and use --source quick."
            )
        return subprocess.call([cli, "test", ".seikika"], cwd=ROOT, env=env)

    preview = args[:1] == ["preview"]
    report = args[:1] == ["report"] and (
        len(args) == 1 or internal_portal(args[1]) or args[1].startswith("-")
    )
    assess = (
        args[:1] == ["assess"]
        and len(args) > 1
        and args[1] in {"brief", "refresh", "findings", "check"}
    )
    if assess and args[1] in {"check", "findings"}:
        assess = len(args) == 2 or internal_portal(args[2]) or args[2].startswith("-")
    elif assess:
        for index, arg in enumerate(args):
            if arg == "--portal":
                assess = index + 1 < len(args) and internal_portal(args[index + 1])
            elif arg.startswith("--portal="):
                assess = internal_portal(arg.split("=", 1)[1])
    offline = any(
        a.split("=")[0] in {"--fixtures", "--replay-inputs", "--dataset"} for a in args
    )
    if preview or (not source and (report or assess)):
        if any(
            a.split("=")[0] in {"--ci", "--update", "--baseline", "--require-fresh"}
            for a in args
        ):
            raise SystemExit("Use --source for gates and baseline changes.")
        if offline and not preview:
            return subprocess.call([cli, *args], env=env)
        if not source:
            install_maintainer(folder)
            if not os.getenv("CI") and args[:2] != ["assess", "refresh"]:
                env["SEIKIKA_LOCAL_OCR_DIR"] = str(folder)
        if preview or report:
            rest = args[2:] if len(args) > 1 and internal_portal(args[1]) else args[1:]
            args = ["report", ".seikika", *rest]
            if "--cache" not in args:
                args.append("--cache")
            if preview and "--timings" not in args:
                args.append("--timings")
        elif args[1] in {"brief", "refresh"}:
            if not any(a.split("=")[0] == "--portal" for a in args):
                args = [*args, "--portal", ".seikika"]
        elif len(args) == 2 or args[2].startswith("-"):
            args = [*args[:2], ".seikika", *args[2:]]
        print(
            f"Local view. Skipping {SKIP}. Use --source for full verification.",
            file=sys.stderr,
        )
        return subprocess.call([cli, *args, "--skip", SKIP], cwd=ROOT, env=env)
    return subprocess.call([cli, *args], env=env)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, subprocess.CalledProcessError) as exc:
        sys.exit(
            f"{exc}\nCheck release v{VERSION} availability or use --source after mise run build."
        )
