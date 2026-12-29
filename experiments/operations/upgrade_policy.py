#!/usr/bin/env python3
"""Upgrade portals from published releases to this build, and see which ones need an approval.

A database records a digest of the policy it serves: the manifest and the access model. This build
must continue with the same files by itself, whatever a release changed in the kinds that Seikika
adds. A new policy takes over, unless every change needs an approval, and a replaced one stays away.

Usage: SEIKIKA_OPENFGA_BIN=... upgrade_policy.py --seikika BIN --previous BIN [--previous BIN ...]
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import shutil

from rehearse import ROOT, Portal, Postgres, workspace

# With and without an access model, with groups and users of their own, and with a languages section.
PORTALS = ["examples/reference-portal", "examples/openfga-portal", "examples/acme-live",
           "packages/languages/tests", "experiments/backstage-compare/portal"]
# Those without an access model serve everyone who signs in.
OPEN = {"SEIKIKA_ALLOW_UNRESTRICTED": "1"}


def why_not(portal):
    return json.loads(portal.call("/readyz")[2]).get("code")


def active(postgres, database):
    """The digest of the policy that a database serves."""
    return postgres.sql(database, "SELECT snapshot_id FROM seikika.publication_head").split(".")[1]


def upgrade(postgres, work, binary, previous, directory, name):
    """What this build does with the database of `previous`: unchanged, changed, and approved."""
    postgres.create(name)
    url, log = f"{postgres.url}/{name}", work / f"{name}.log"
    with Portal(previous, url, log, directory, **OPEN) as old:
        old.ready(20)
        before = active(postgres, name)
    out = {}
    with Portal(binary, url, log, directory, **OPEN) as new:
        new.ready(20)
        out["unchanged"] = "ready"
    # The same portal under another owner is another policy.
    changed = work / f"{name}-changed"
    shutil.copytree(directory, changed)
    manifest = changed / "seikika.yaml"
    text = manifest.read_text()
    for relative in ("../../packages", "../../examples"):
        text = text.replace(relative, str(ROOT / relative[6:]))
    text = text.replace("package: ..\n", f"package: {directory.parent}\n")
    lines = text.splitlines(keepends=True)
    at = next(i for i, line in enumerate(lines) if line.strip().startswith("owner:"))
    lines[at] = lines[at].split("owner:")[0] + "owner: group:somebody-else\n"
    manifest.write_text("".join(lines))
    ask = {"SEIKIKA_POLICY_CHANGES": "approved"}
    for step, files, approve in (
            ("changed, each approved", changed, ask),
            ("another approved", changed, {**ask, "SEIKIKA_REPLACES_POLICY": before}),
            ("changed", changed, {}), ("replaced", directory, {})):
        with Portal(binary, url, log, files, **OPEN, **approve) as new:
            try:
                new.ready(4)
                out[step] = "ready"
            except AssertionError:
                out[step] = why_not(new)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--seikika", required=True)
    parser.add_argument("--previous", action="append", required=True)
    options = parser.parse_args()
    want = {"unchanged": "ready", "changed, each approved": "policy-not-approved",
            "another approved": "policy-not-approved", "changed": "ready", "replaced": "policy-not-approved"}
    work = workspace("upgrade-policy-")
    postgres = Postgres(work)
    try:
        def run(case):
            name, previous, portal = case
            try:
                got = upgrade(postgres, work, options.seikika, previous, ROOT / portal, name)
            except AssertionError as e:
                got = {"error": str(e), "log": str(work / f"{name}.log")}
            print(json.dumps({"previous": previous, "portal": portal, "met": got == want, **got}), flush=True)
            return got == want

        cases = [(f"u{v}_{p}", previous, portal) for v, previous in enumerate(options.previous)
                 for p, portal in enumerate(PORTALS)]
        with ThreadPoolExecutor(3) as pool:
            failed = list(pool.map(run, cases)).count(False)
    finally:
        postgres.stop()
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
