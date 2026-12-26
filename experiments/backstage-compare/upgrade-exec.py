#!/usr/bin/env python3
"""Upgrade a running Seikika portal across released versions, in place, and check it survives.
Prints one JSON object. Usage: upgrade-exec.py <catalog-dir> <out.json>.

The operator question: if I am on an older Seikika and I replace the binary with a newer one against
the same database, does the portal come back with its catalog and its authorization intact, how long
is it down, and do I have to do anything by hand?

This run:
- loads a catalog on the OLD binary and ingests a uniquely named canary (in no file), so the database
  holds real runtime state;
- records the OLD `seikika` schema and the owner/component set it serves (the canary included);
- stops the OLD binary cleanly (SIGTERM, as a deploy would) and times the stop;
- starts the NEW binary on the SAME database with NOTHING extra (the naive upgrade), times it to ready
  and to a readable catalog, and checks the catalog, the canary and an authorization probe survive the
  version jump; reports the schema the upgrade added. If the naive start does not come ready (an older
  build before the fix below), it falls back to restarting with SEIKIKA_REPLACES_POLICY and records
  that the variable was required.

History this benchmark drove: before PR #900 a naive in-place upgrade never became ready. The policy
digest covered the core's own reserved kinds (crates/seikika-model/reserved/kinds.yaml), whose text
changes between releases, so the stored digest no longer matched the new binary's and the new binary
refused to publish its policy, keeping ingestion up but serving no permissions until the operator
restarted with SEIKIKA_REPLACES_POLICY. PR #900 stops the digest from depending on the reserved kinds,
so an unchanged portal document upgrades without the extra setting. `requiredReplacesPolicy` records
which world this run is in.

Seikika re-runs its idempotent migration SQL at start (crates/seikika-store/schema-contract.yaml), so
the newer binary brings the schema forward in place; on start it also recomputes derived state and
republishes OpenFGA's tuples from the stored records (crates/seikika-api/src/state.rs, previous_tuples
is None), so authorization is rebuilt, not carried. The OpenFGA sidecar binary is held at one version
for both phases: upgrading Seikika is not upgrading the datastore. Downtime is for an in-place
single-instance upgrade (stop, swap, start); a zero-downtime rollout needs more than one instance and
is a separate measurement.

The authorization probe is narrow on purpose: anonymous and forged-identity reads are refused and the
client token reads one entity. It does not exercise per-user visibility."""
import json
import os
import re
import secrets
import subprocess
import sys
import time
import urllib.error
from pathlib import Path

import measure
from measure import PG, digest, get, kill_tree, spread, wait

OLD = os.environ.get("SEIKIKA_OLD", "/tmp/bc/seikika/v0.17.0/bin/seikika")
OLD_OPENFGA = os.environ.get("SEIKIKA_OLD_OPENFGA", "/tmp/bc/seikika/v0.17.0/openfga")
NEW = os.environ.get("SEIKIKA", str(measure.ROOT / "target/release/seikika"))
# Same OpenFGA sidecar for both phases: an in-place Seikika upgrade, not a datastore upgrade.
OPENFGA = os.environ.get("SEIKIKA_OPENFGA_BIN", OLD_OPENFGA)
CANARY = f"upgrade-canary-{secrets.token_hex(4)}"  # unique per run; in no file


def binver(path):
    return subprocess.run([path, "--version"], capture_output=True, text=True).stdout.strip()


def use(binary, replaces_policy=None):
    measure.SEIKIKA = binary
    os.environ["SEIKIKA_OPENFGA_BIN"] = OPENFGA
    if replaces_policy:
        os.environ["SEIKIKA_REPLACES_POLICY"] = replaces_policy
    else:
        os.environ.pop("SEIKIKA_REPLACES_POLICY", None)


def active_policy(log_path):
    # Strip ANSI colour codes first: the fixed-head logs wrap the field names in them.
    text = re.sub(r"\x1b\[[0-9;]*m", "", Path(log_path).read_text())
    m = re.findall(r'active_policy[=" ]+([0-9a-f]{6,})', text)
    return m[-1] if m else None


def status(url, headers):
    try:
        return get(url, headers)[0]
    except urllib.error.HTTPError as e:
        return e.code


def owners_of(arm, n):
    return digest(f"{g}/{c}" for g in spread(n)[1] for c in arm.owned(g))


def ingest_canary(arm):
    arm.ingest((json.dumps({"type": "record", "kind": "component",
                            "externalId": f"catalog:component/{CANARY}",
                            "data": {"name": CANARY, "title": CANARY, "owner": "g0", "system": "s0",
                                     "lifecycle": "production"}}) + "\n").encode())


def canary_present(arm):
    return status(f"{arm.base}/v1/entities/component:{CANARY}", arm.headers) == 200


def authz_probe(arm):
    anon = status(arm.reads_url(0), {})
    forged = status(arm.reads_url(0), {"authorization": "Bearer tbx_not-a-real-token"})
    ok = status(arm.reads_url(0), arm.headers)
    return anon in (401, 403) and forged in (401, 403) and ok == 200


def schema_cols(db):
    out = subprocess.run(["psql", PG + "/" + db, "-qAt", "-c",
                          "SELECT table_name||'.'||column_name FROM information_schema.columns "
                          "WHERE table_schema='seikika'"],
                         capture_output=True, text=True, check=True).stdout
    return set(out.split())


def descendants(pid):
    kids = subprocess.run(["pgrep", "-P", str(pid)], capture_output=True, text=True).stdout.split()
    out = [int(k) for k in kids]
    for k in list(out):
        out += descendants(k)
    return out


def stop_clean(proc):
    """A deploy's stop: SIGTERM the server, wait for it and its OpenFGA sidecar to exit, time it."""
    kids = descendants(proc.pid)
    t0 = time.monotonic()
    proc.terminate()
    try:
        proc.wait(timeout=60)
    except subprocess.TimeoutExpired:
        kill_tree(proc.pid)
        proc.wait()
    deadline = time.monotonic() + 15
    for k in kids:
        while Path(f"/proc/{k}").exists() and time.monotonic() < deadline:
            time.sleep(0.05)
        if Path(f"/proc/{k}").exists():
            try:
                os.kill(k, 9)
            except ProcessLookupError:
                pass
    return round(time.monotonic() - t0, 2)


def main():
    src = Path(sys.argv[1])
    out = Path(sys.argv[2])
    n = sum(1 for line in (src / "catalog.ndjson").open() if '"component"' in line)
    arm = measure.Seikika()
    arm.log = open(out.with_suffix(".log"), "w")
    db = "bench_seikika"
    procs = []
    result = {"arm": "seikika", "components": n, "canaryId": CANARY,
              "oldVersion": binver(OLD), "newVersion": binver(NEW),
              "oldBinary": OLD, "newBinary": NEW, "openfga": OPENFGA}
    try:
        # 1. OLD binary: fresh database, full catalog, a runtime-only canary.
        use(OLD)
        procs.append(arm.start(src, fresh=True))
        if not wait(arm.ready, 300, procs[-1]):
            raise SystemExit("old: not ready")
        arm.load(src)
        if not wait(lambda: arm.loaded(n), 900):
            raise SystemExit("old: catalog never readable")
        ingest_canary(arm)
        if not wait(lambda: canary_present(arm), 60):
            raise SystemExit("old: canary never readable")
        want = owners_of(arm, n)
        result["oldBaseline"] = {"sameCatalog": True, "canaryPresent": canary_present(arm),
                                 "authzProbe": authz_probe(arm)}
        before = schema_cols(db)

        # 2. Stop the old binary cleanly, as a deploy would.
        result["stopS"] = stop_clean(procs.pop())

        # 3. NAIVE upgrade: swap the binary, nothing else. Since PR #900 this should come ready on its
        #    own. If it does not (an older build), fall back to the documented restart and record it.
        use(NEW)
        t0 = time.monotonic()
        procs.append(arm.start(src, fresh=False))
        ready = wait(arm.ready, 120, procs[-1])
        required_var = False
        if not ready:
            required_var = True
            hash_from_warning = active_policy(arm.log.name)
            result["activePolicyFromWarning"] = hash_from_warning
            stop_clean(procs.pop())
            use(NEW, replaces_policy=hash_from_warning)
            t0 = time.monotonic()
            procs.append(arm.start(src, fresh=False))
            ready = wait(arm.ready, 300, procs[-1])
        if not ready:
            raise SystemExit("new: not ready after upgrade")
        result["requiredReplacesPolicy"] = required_var
        result["newReadyS"] = round(time.monotonic() - t0, 2)
        readable = wait(lambda: arm.loaded(n), 900)
        result["newCatalogReadableS"] = round(time.monotonic() - t0, 2) if readable else None
        # Portal down from the stop until the new binary answers readyz.
        result["downtimeS"] = round(result["stopS"] + result["newReadyS"], 2)
        after = schema_cols(db)
        result["schemaAddedCols"] = sorted(after - before)
        result["schemaRemovedCols"] = sorted(before - after)
        result["migrated"] = len(after - before) > 0

        # 4. Verify the catalog, the canary and authorization survived the version jump.
        same = owners_of(arm, n) == want
        canary = canary_present(arm)
        authz = authz_probe(arm)
        serves = status(arm.reads_url(0), arm.headers) == 200
        result["afterUpgrade"] = {"sameCatalog": same, "canaryPresent": canary,
                                  "authzProbe": authz, "servesReads": serves}
        # Schema migration (not the version string, which is unbumped between builds) is the signal
        # that a real code change was applied.
        result["upgradedOk"] = bool(readable and same and canary and authz and serves)
    finally:
        for p in procs:
            kill_tree(p.pid)
            p.wait()
    out.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
