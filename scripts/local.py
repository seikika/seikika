"""Run a pinned Seikika release locally. CI and generated artifacts use source builds."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "mise.toml").read_text())["vars"]["seikika_release"]
TOOLS = (
    "seikika",
    "seikika-facts",
    "seikika-meta-signals",
    "seikika-connector-runner",
    "seikika-connector-federation",
    "seikika-connector-assessments",
    "seikika-connector-tokei",
)
SKIP = (
    "runner,rust-coverage,py-coverage,js-coverage,surfaces,workflow-inventory,"
    "ci-lint,github-actions,maintainer-openssf,maintainer-writing,maintainer-shell,"
    "maintainer-task-runner,maintainer-language-checks,module-coupling,"
    "maintainer-advisories,maintainer-package-contract,maintainer-review,maintainer-review-tokei"
)


def verify(folder):
    repair = f"Move {folder} aside, then run" if folder.exists() else "Run"
    hint = f"{repair} python3 scripts/local.py setup."
    missing = [
        name
        for name in TOOLS
        if not (folder / name).is_file() or not os.access(folder / name, os.X_OK)
    ]
    if missing:
        raise SystemExit(f"{folder} lacks {', '.join(missing)}. {hint}")
    actual = subprocess.check_output(
        [folder / "seikika", "--version"], text=True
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
        print(f"Installed Seikika {VERSION} and connectors in {folder}")
    else:
        verify(folder)


def main(args):
    folder = ROOT / "target" / "local" / VERSION
    if args == ["setup"]:
        setup(folder)
        return 0
    source = args[:1] == ["--source"]
    if source:
        folder = ROOT / "target/debug"
        args = args[1:]
        if not (folder / "seikika").is_file():
            raise SystemExit("Run mise run build first.")
    else:
        verify(folder)
    env = dict(
        os.environ,
        SEIKIKA_BIN_DIR=str(folder),
        SEIKIKA_CONNECTORS_DIR=str(folder),
        PATH=str(folder) + os.pathsep + os.environ["PATH"],
    )
    cli = folder / "seikika"
    if args in ([], ["quick"], ["preview"]):
        if subprocess.call([cli, "validate", ".seikika"], cwd=ROOT, env=env):
            raise SystemExit(
                "Check the manifest. For unreleased features, build and use --source quick."
            )
        if args != ["preview"]:
            return subprocess.call([cli, "test", ".seikika"], cwd=ROOT, env=env)
        skip = SKIP if source else "maintainer," + SKIP
        print(
            f"Partial report. Skipping {skip}. Use scripts/self-report.sh for verification.",
            file=sys.stderr,
        )
        return subprocess.call(
            [cli, "report", ".seikika", "--cache", "--timings", "--skip", skip],
            cwd=ROOT,
            env=env,
        )
    return subprocess.call([cli, *args], env=env)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, subprocess.CalledProcessError) as exc:
        sys.exit(
            f"{exc}\nCheck release v{VERSION} availability or use --source after mise run build."
        )
