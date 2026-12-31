#!/usr/bin/env python3
"""Static facts about each product as an adopter installs it: bytes on disk, third-party packages,
the files and lines the adopter owns, known vulnerabilities, and release provenance. Prints one
JSON object per product. Usage: footprint.py <out.json>, with prepare.sh's env.sh loaded.

Seikika is what its release image adds to a base system: the binaries in /usr/local/bin, OpenFGA
among them. Its packages are the release's Cargo.lock, the Go modules built into OpenFGA
(`go version -m`) and what the UI and the offline report, both bundled into the binary, resolve to
in the release's pnpm-lock.yaml.
Backstage is a `@backstage/create-app` app (BS_SRC, as generated) and its production install
(BS_APP: `yarn workspaces focus --all --production` plus `yarn build:backend`, as the template's
Dockerfile does), plus the Node runtime it needs. Neither side counts its base system."""
import base64
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RELEASE = os.environ["SEIKIKA_RELEASE"]
IMAGE = os.environ["SEIKIKA_IMAGE"]
ARCHIVES = Path(os.environ["SEIKIKA_ARCHIVES"])
OPENFGA = Path(os.environ["SEIKIKA_OPENFGA_BIN"])
OSV = os.environ["OSV_SCANNER"]
# The npm workspaces bundled into the binary (crates/seikika-api and crates/seikika-cli embed them).
BUNDLED = ["npm/ui", "npm/report-ui"]
BS_SRC = Path(os.environ["BS_SRC"])
BS_APP = Path(os.environ["BS_APP"])
NODE = Path(os.environ["NODE_HOME"])
# Packages checked for npm provenance: the template's core backend and CLI.
BS_PACKAGES = ["@backstage/create-app", "@backstage/cli", "@backstage/backend-defaults",
               "@backstage/plugin-catalog-backend", "@backstage/core-components"]
# What an adopter writes for a first portal with Seikika: the starter, minus its tests.
STARTER = "examples/repo-portal-starter"
METHODS = set()  # how release provenance was checked, for the record
CODE = {".ts", ".tsx", ".js", ".jsx", ".json", ".yaml", ".yml", ".md", ".hbs", ""}


def du(path):
    out = subprocess.run(["du", "-sbL", str(path)], capture_output=True, text=True, check=True)
    return int(out.stdout.split()[0])


def owned(root, skip=("node_modules", ".git", "dist", "dist-types", ".yarn")):
    """Files and lines the adopter keeps in their repository and maintains."""
    files = lines = 0
    for p in root.rglob("*"):
        if not p.is_file() or any(s in p.relative_to(root).parts for s in skip):
            continue
        if p.suffix not in CODE or p.name == "yarn.lock":
            continue
        files += 1
        lines += sum(1 for _ in p.open(errors="replace"))
    return files, lines


def at_release(path, into):
    """One path of the repository as the release tagged it, not as the checkout has it."""
    tar = subprocess.run(["git", "archive", RELEASE, path], cwd=ROOT, check=True,
                         capture_output=True).stdout
    subprocess.run(["tar", "-x", "-C", str(into)], input=tar, check=True)
    return into / path


def seikika_install():
    out = subprocess.run(["docker", "run", "--rm", "--entrypoint", "du", IMAGE, "-sbL",
                          "/usr/local/bin"], capture_output=True, text=True, check=True)
    names = sorted(ARCHIVES.glob("*.tar.xz"))
    verify = subprocess.run(["gh", "attestation", "verify", str(names[0]), "-R", "seikika/seikika"],
                            capture_output=True)
    check = verified if verify.returncode == 0 else attested
    METHODS.add(check.__doc__.split(":")[0])
    with ThreadPoolExecutor(4) as pool:
        count = sum(pool.map(check, names))
    return {"installBytes": int(out.stdout.split()[0]), "artifacts": len(names),
            "provenanceVerified": count}


def verified(archive):
    """gh attestation verify: the signature chain and this repository's identity."""
    return subprocess.run(["gh", "attestation", "verify", str(archive), "-R", "seikika/seikika"],
                          capture_output=True).returncode == 0


def attested(archive):
    """attestation statement: GitHub holds SLSA provenance for this repository that names this
    file's digest. Used where Sigstore's trust root is unreachable; it checks no signature."""
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    r = subprocess.run(["gh", "api", f"repos/seikika/seikika/attestations/sha256:{digest}"],
                       capture_output=True, text=True)
    if r.returncode != 0:
        return False
    for a in json.loads(r.stdout).get("attestations", []):
        statement = json.loads(base64.b64decode(a["bundle"]["dsseEnvelope"]["payload"]))
        if (statement["predicateType"].startswith("https://slsa.dev/provenance/")
                and any(s["digest"].get("sha256") == digest for s in statement["subject"])):
            return True
    return False


def cargo_packages(lockfile):
    blocks = Path(lockfile).read_text().split("[[package]]")[1:]
    # Workspace members have no `source`; everything else is third-party, dev dependencies too.
    return sum(1 for b in blocks if "\nsource = " in b)


def go_modules(binary):
    """Modules built into a Go binary, the main module and the standard library excluded."""
    out = subprocess.run(["go", "version", "-m", str(binary)], capture_output=True, text=True,
                         check=True).stdout
    return sum(1 for ln in out.splitlines() if ln.split()[:1] == ["dep"])


def pnpm_packages(lockfile, importers):
    """`name@version` of every package the workspaces resolve to, development dependencies
    included, following workspace links."""
    lock = yaml.safe_load(Path(lockfile).read_text())
    found, seen, todo = set(), set(), [("importer", i) for i in importers]
    while todo:
        node = todo.pop()
        if node in seen:
            continue
        seen.add(node)
        kind, key = node
        entry = (lock["importers"] if kind == "importer" else lock["snapshots"]).get(key) or {}
        for group in ("dependencies", "devDependencies", "optionalDependencies"):
            for name, dep in (entry.get(group) or {}).items():
                version = dep["version"] if isinstance(dep, dict) else dep
                if version.startswith("link:"):
                    base = key if kind == "importer" else "."
                    todo.append(("importer", os.path.normpath(os.path.join(base, version[5:]))))
                    continue
                # An aliased dependency already names its package: `name@version`.
                full = version if version in lock["snapshots"] else f"{name}@{version}"
                found.add(full.split("(")[0])
                todo.append(("snapshot", full))
    return found


def yarn_packages(lockfile):
    """Third-party resolutions in a Yarn lockfile, development dependencies included, as
    Cargo.lock counts them."""
    lines = Path(lockfile).read_text().splitlines()
    return sum(1 for ln in lines if ln.startswith("  resolution:") and "@workspace:" not in ln)


def vulns(*targets):
    """Advisories, and those with CVSS ≥ 7, in lockfiles and Go binaries. An advisory without a
    score (Go's own database rates none) counts as known, not high. A target is a path, or a path
    and the packages in it that count."""
    found = []
    for target in targets:
        path, only = target if isinstance(target, tuple) else (target, None)
        found += scan(Path(path), only)
    return found


def scan(target, only=None):
    if target.suffix in (".lock", ".json", ".yaml"):
        args = ["-L", str(target)]
    else:
        alone = Path(tempfile.mkdtemp(prefix="osv-bin-"))
        shutil.copy(target, alone)
        args = ["--experimental-plugins", "go/binary", "-r", str(alone)]
    # The advisory databases are downloaded and matched here, so both arms read one state of them
    # and no package list leaves the machine.
    r = subprocess.run([OSV, "scan", "source", "--offline-vulnerabilities",
                        "--download-offline-databases", "--format", "json", *args],
                       capture_output=True, text=True)
    if r.returncode not in (0, 1):  # 1: vulnerabilities found
        sys.exit(f"osv-scanner on {target.name}: {r.stderr[-500:]}")
    found = []
    for res in json.loads(r.stdout)["results"]:
        for pkg in res.get("packages", []):
            name = f"{pkg['package']['name']}@{pkg['package']['version']}"
            if only is not None and name not in only:
                continue
            for g in pkg.get("groups", []):
                found.append({"package": name, "ids": g["ids"],
                              "severity": float(g.get("max_severity") or 0)})
    return found


def high(found):
    return sum(1 for v in found if v["severity"] >= 7.0)


def npm_provenance():
    """How many of BS_PACKAGES carry an npm provenance attestation, at the installed version."""
    lock = (BS_SRC.parent / "app" / "yarn.lock").read_text()
    have = 0
    for name in BS_PACKAGES:
        url = "https://registry.npmjs.org/" + name.replace("/", "%2f")
        with urllib.request.urlopen(url, timeout=30) as r:
            meta = json.load(r)
        found = re.search(rf'resolution: "{re.escape(name)}@npm:([^"]+)"', lock)
        version = found[1] if found else os.environ["BS_SRC"].split("/")[-2]  # create-app itself
        have += bool(meta["versions"][version].get("dist", {}).get("attestations"))
    return have


def main():
    tree = Path(tempfile.mkdtemp(prefix="seikika-release-"))
    install = seikika_install()
    tbx_files, tbx_lines = owned(at_release(STARTER, tree), skip=("tests", "fixtures"))
    cargo, pnpm = at_release("Cargo.lock", tree), at_release("pnpm-lock.yaml", tree)
    ui = pnpm_packages(pnpm, BUNDLED)
    tbx_vulns = vulns(cargo, OPENFGA, (pnpm, ui))
    bs_files, bs_lines = owned(BS_SRC)
    bs_vulns = vulns(BS_APP / "yarn.lock")
    parts = {"crates": cargo_packages(cargo), "goModules": go_modules(OPENFGA), "npm": len(ui)}
    out = {
        "seikika": {
            "installMb": round(install["installBytes"] / 1e6, 1),
            "thirdPartyPackages": sum(parts.values()), "thirdPartyParts": parts,
            "adopterFiles": tbx_files, "adopterLines": tbx_lines,
            "knownVulns": len(tbx_vulns), "highVulns": high(tbx_vulns),
            "provenancePercent": round(100 * install["provenanceVerified"] / install["artifacts"]),
            "provenanceMethod": sorted(METHODS), "advisories": tbx_vulns,
        },
        "backstage": {
            "installMb": round((du(BS_APP) + du(NODE)) / 1e6, 1),
            "thirdPartyPackages": yarn_packages(BS_APP / "yarn.lock"),
            "adopterFiles": bs_files, "adopterLines": bs_lines,
            "knownVulns": len(bs_vulns), "highVulns": high(bs_vulns),
            "provenancePercent": round(100 * npm_provenance() / len(BS_PACKAGES)),
            "advisories": bs_vulns,
        },
    }
    shutil.rmtree(tree)
    Path(sys.argv[1]).write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps({arm: {k: v for k, v in facts.items() if k != "advisories"}
                      for arm, facts in out.items()}, indent=2))


if __name__ == "__main__":
    main()
