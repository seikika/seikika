#!/usr/bin/env python3
"""Check that every tool version pinned in this repository agrees with mise.toml.

    python3 scripts/check-pins.py                       # files only (mise run check:pins)
    python3 scripts/check-pins.py --seikika SEIKIKA     # also the portal's pins (check:pins:portal)

mise.toml's [tools] table is the one list of maintainer tool versions. Every other place that
names a version must agree with it: scripts/ci-tools.sh (the SHA-256-pinned downloads that CI, the
Cloudflare build and the site preview install), the mise-tasks action, the pnpm and cargo-dist
pins, ruff.toml's required-version, the hashed requirements files, the `engines.node` floor of
every tracked package.json (no lower than mise.toml's node major) and, with --seikika, the tools
the Seikika-for-Seikika portal pins (`seikika tools config .seikika --for mise`), which
`seikika doctor` enforces.

Exit status: 0 when every pin agrees, 1 when one disagrees or a site cannot be read (each is
printed as `FILE: what disagrees`), 2 on a usage error. Needs Python 3.11 or later (tomllib), git
(to list the tracked package.json files) and, for --seikika, a built seikika binary.
"""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]

# ci-tools.sh case names that carry a mise.toml tool. `mise` is mise.toml's min_version.
CI_TOOLS = {
    "openfga": "openfga",
    "vale": "aqua:vale-cli/vale",
    "zizmor": "zizmor",
    "actionlint": "aqua:rhysd/actionlint",
    "cargo-mutants": "github:sourcefrog/cargo-mutants",
    "fga": "github:openfga/cli",
    "gofmt": "go",
    "scorecard": "scorecard",
    "osv-scanner": "osv-scanner",
    "shellcheck": "aqua:koalaman/shellcheck",
    "shfmt": "aqua:mvdan/sh",
    "bats": "aqua:bats-core/bats-core",
    "ocr": "npm:@alibaba-group/open-code-review",
    "mise": "min_version",
}
# ci-tools.sh entries mise.toml deliberately does not carry, and why.
CI_ONLY = {
    "staticcheck": "Go lint for experiments; no maintainer task runs it",
    "opa": "the infrastructure example's policy tests in CI; no maintainer task runs it",
    "promtool": "the alert rules' tests in CI, from Prometheus's release archive",
    "rustsec-osv": "a database commit, not a tool version",
}
# package.json directories whose engines.node may stay below mise.toml's node, and why. A manifest
# with no engines.node is left to maintainer-package's engines-declared rule.
NODE_FLOOR_EXEMPT = {
    "experiments/": "each experiment records the runtime it ran on; CI runs typescript-builder on Node 22",
    "extensions/connectors/node/": "the connector SDK supports Node 22.18+ (extensions/connectors/verification.md)",
}


def short(tool):
    """The name a tool goes by across installers: `aqua:rhysd/actionlint` and `actionlint`,
    `pipx:ruff` and `ruff`, `aqua:google/osv-scanner` and `osv-scanner`."""
    return tool.split(":", 1)[-1].rsplit("/", 1)[-1]


def version(value):
    return value["version"] if isinstance(value, dict) else str(value)


class Pins:
    def __init__(self):
        config = tomllib.loads((ROOT / "mise.toml").read_text(encoding="utf-8"))
        self.tools = {name: version(value) for name, value in config["tools"].items()}
        self.tools["min_version"] = config["min_version"]
        self.problems = []

    def expect(self, where, tool, found):
        want = self.tools.get(tool)
        if want is None:
            self.problems.append(f"{where}: pins {tool} {found}, which mise.toml does not list")
        elif found != want:
            self.problems.append(f"{where}: pins {tool} {found}, mise.toml pins {want}")

    def read(self, path):
        try:
            return (ROOT / path).read_text(encoding="utf-8")
        except OSError as error:
            self.problems.append(f"{path}: cannot read: {error.strerror}")
            return ""


def check_ci_tools(pins):
    path = "scripts/ci-tools.sh"
    text = pins.read(path)
    cases = re.findall(r"^\s{4}([a-z-]+)\)(.*?)(?=^\s{4}[a-z-]+\)|^\s{4}\*\)|^\s*esac)", text, re.M | re.S)
    if not cases:
        pins.problems.append(f"{path}: no tool cases found")
    for name, body in cases:
        if name in CI_ONLY:
            continue
        if name not in CI_TOOLS:
            pins.problems.append(f"{path}: installs {name}; add it to mise.toml or to CI_ONLY in this script")
            continue
        # A release download or tag (`/download/v1.2.3/`), or an npm tarball (`/-/name-1.2.3.tgz`).
        found = re.search(r"/(?:download|tags)/v?(\d+(?:\.\d+)+)(?=[/\s]|$)", body, re.M) or re.search(
            r"/-/[\w.-]+?-(\d+(?:\.\d+)+)\.tgz", body
        ) or re.search(r"-go(\d+(?:\.\d+)+)\.linux-", body)
        if not found:
            pins.problems.append(f"{path}: no release version in the {name} case")
            continue
        pins.expect(f"{path} ({name})", CI_TOOLS[name], found.group(1))


def check_files(pins):
    workflow = ".github/workflows/ci.yml"
    go = re.search(r"\bgo-version:\s*(\d+(?:\.\d+)+)", pins.read(workflow))
    pins.expect(workflow, "go", go.group(1) if go else "nothing")

    action = ".github/actions/mise-tasks/action.yml"
    found = re.search(r"^\s+version:\s*(\S+)", pins.read(action), re.M)
    pins.expect(action, "min_version", found.group(1) if found else "nothing")

    manifest = json.loads(pins.read("package.json") or "{}")
    pins.expect("package.json (packageManager)", "pnpm", manifest.get("packageManager", "").removeprefix("pnpm@"))

    found = re.search(r"^yamark==(\S+)", pins.read("scripts/requirements-yamark.txt"), re.M)
    pins.expect("scripts/requirements-yamark.txt", "pypi:yamark", found.group(1) if found else "nothing")

    publish_pin = re.search(r"^uv==(\S+)", pins.read("scripts/requirements-publish.txt"), re.M)
    pins.expect("scripts/requirements-publish.txt", "uv", publish_pin.group(1) if publish_pin else "nothing")

    # ruff refuses to run at any other version than the config's required-version (#491).
    required = tomllib.loads(pins.read("ruff.toml") or "").get("required-version", "nothing")
    pins.expect("ruff.toml (required-version)", "ruff", required.removeprefix("=="))

    dist = tomllib.loads(pins.read("dist-workspace.toml") or "")
    pins.expect("dist-workspace.toml", "cargo-dist", dist.get("dist", {}).get("cargo-dist-version", "nothing"))
    for path in (".github/actions/install-dist/action.yml", ".github/workflows/release.yml"):
        text = pins.read(path)
        found = set(re.findall(r"cargo-dist/releases/download/v(\d[\d.]*)/", text))
        found |= set(re.findall(r"DIST_VERSION:\s*[\"']?v(\d[\d.]*)", text))
        if not found:
            pins.problems.append(f"{path}: no cargo-dist version found")
        for each in sorted(found):
            pins.expect(path, "cargo-dist", each)

    pattern = r"^pyyaml==(\S+)"
    report = re.search(pattern, pins.read("scripts/requirements-report.txt"), re.M | re.I)
    portal = re.search(pattern, pins.read("examples/reference-portal/tools/requirements.txt"), re.M | re.I)
    if not report or not portal or report.group(1) != portal.group(1):
        pins.problems.append(
            "scripts/requirements-report.txt: pins pyyaml "
            f"{report.group(1) if report else 'nothing'}, examples/reference-portal/tools/requirements.txt "
            f"pins {portal.group(1) if portal else 'nothing'}"
        )


def node_floor(spec):
    """The lowest Node major a range admits (`>=24` and `^24.1 || 26` give 24), or None when an
    alternative has no lower bound (`<26`, `*`)."""
    majors = [re.match(r"\s*(?:>=|\^|~|=)?\s*v?(\d+)", each) for each in spec.split("||")]
    return None if not all(majors) else min(int(each.group(1)) for each in majors)


def check_node_engines(pins):
    want = re.match(r"\d+", pins.tools.get("node", ""))
    if not want:
        pins.problems.append("mise.toml: [tools] has no node major to compare engines.node with")
        return
    try:
        listed = subprocess.run(["git", "ls-files", "-z", "--", "package.json", "*/package.json"], cwd=ROOT,
                                capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError) as error:
        pins.problems.append(f"package.json: `git ls-files` failed: {error}")
        return
    for path in sorted(filter(None, listed.split("\0"))):
        if any(path.startswith(prefix) for prefix in NODE_FLOOR_EXEMPT):
            continue
        try:
            manifest = json.loads(pins.read(path) or "{}")
        except ValueError as error:
            pins.problems.append(f"{path}: cannot parse: {error}")
            continue
        engines = manifest.get("engines") if isinstance(manifest, dict) else None
        spec = engines.get("node") if isinstance(engines, dict) else None
        if spec is None:
            continue
        floor = node_floor(str(spec))
        if floor is None or floor < int(want.group()):
            pins.problems.append(f"{path}: engines.node {spec!r} admits Node below {want.group()}, mise.toml pins "
                                 f"node {pins.tools['node']}; raise the floor or add the directory to NODE_FLOOR_EXEMPT")


def check_portal(pins, seikika):
    try:
        listed = subprocess.run([seikika, "tools", "config", ".seikika", "--for", "mise"], cwd=ROOT,
                                capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError) as error:
        pins.problems.append(f".seikika: `seikika tools config` failed: {error}")
        return
    by_short = {short(name): name for name in pins.tools}
    for name, value in tomllib.loads(listed).get("tools", {}).items():
        tool = by_short.get(short(name), name)
        pins.expect(f".seikika (tools: {name})", tool, version(value))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--seikika", metavar="BIN", help="also compare the portal's pins, read with this binary")
    args = parser.parse_args(argv)
    pins = Pins()
    check_ci_tools(pins)
    check_files(pins)
    check_node_engines(pins)
    if args.seikika:
        check_portal(pins, args.seikika)
    for problem in pins.problems:
        print(problem, file=sys.stderr)
    if pins.problems:
        print("mise.toml's [tools] is the source of truth: change the other site to match", file=sys.stderr)
        return 1
    print("every pinned tool version agrees with mise.toml")
    return 0


if __name__ == "__main__":
    sys.exit(main())
