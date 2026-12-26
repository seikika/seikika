#!/usr/bin/env python3
"""Roll a Seikika portal back to the previous version after an upgrade, two ways, and check what
comes back. Prints one JSON object. Usage: rollback-exec.py <catalog-dir> <out.json>.

The operator question: I upgraded, something is wrong, can I get back to the version I was on? Two
paths are measured:

1. IN-PLACE DOWNGRADE: just put the old binary back on the upgraded database, no restore. This is the
   fast thing an operator reaches for first.
2. RESTORE-FROM-BACKUP: restore the dump taken before the upgrade and start the old binary on it.

This run loads a 10k catalog and a runtime canary on the OLD binary (the version we roll back to),
takes a pre-upgrade backup, upgrades to the NEW binary, then tries both paths back and reports which
works, how long each is down, and whether the catalog, the canary and authorization survive.

What to expect, and why. Restore-from-backup is the supported path: the restored dump carries the old
published policy and the old schema, so the old binary's candidate policy matches the stored one and it
comes ready on its own. The in-place downgrade is the hard case: the new binary migrated the schema
forward (migration 0011, history trimming, is new in the fixed head and the old binary does not know
it) and published its own policy, so putting the old binary back means an older binary on a newer
schema and a policy it may not be authorized to replace. This run measures what actually happens rather
than assuming.

Seikika re-runs idempotent migration SQL at start and republishes OpenFGA tuples from stored records
(crates/seikika-api/src/state.rs). The OpenFGA sidecar binary is held at one version throughout.

The authorization probe is narrow on purpose: anonymous and forged-identity reads are refused and the
client token reads one entity. It does not exercise per-user visibility."""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import measure
from backup import (
    CANARY,
    authz_probe,
    canary_present,
    dump_db,
    ingest_canary,
    owners_of,
    pg_bin,
    restore_db,
    status,
)
from measure import PG, kill_tree, wait

OLD = os.environ.get("SEIKIKA_OLD", "/tmp/bc/seikika/v0.19.0-effort/seikika")
OLD_OPENFGA = os.environ.get("SEIKIKA_OLD_OPENFGA", "/tmp/bc/seikika/v0.17.0/openfga")
NEW = os.environ.get("SEIKIKA", str(measure.ROOT / "target/release/seikika"))
OPENFGA = os.environ.get("SEIKIKA_OPENFGA_BIN", OLD_OPENFGA)
DUMP = Path(os.environ.get("WORK", "/tmp/bc")) / "rollback"
DB = "bench_seikika"


def use(binary, replaces_policy=None):
    measure.SEIKIKA = binary
    os.environ["SEIKIKA_OPENFGA_BIN"] = OPENFGA
    if replaces_policy:
        os.environ["SEIKIKA_REPLACES_POLICY"] = replaces_policy
    else:
        os.environ.pop("SEIKIKA_REPLACES_POLICY", None)


def binver(path):
    return subprocess.run([path, "--version"], capture_output=True, text=True).stdout.strip()


def active_policy(log_path):
    # Strip ANSI colour codes first: the fixed-head logs wrap the field names in them.
    text = re.sub(r"\x1b\[[0-9;]*m", "", Path(log_path).read_text())
    m = re.findall(r'active_policy[=" ]+([0-9a-f]{6,})', text)
    return m[-1] if m else None


def kill_connections(db):
    """Drop any lingering backends (the OpenFGA sidecar can hold one briefly after a clean stop) so
    the restore's dropdb does not fail with 'database is being accessed by other users'."""
    subprocess.run([pg_bin("psql"), PG + "/postgres", "-qAt", "-c",
                    f"SELECT pg_terminate_backend(pid) FROM pg_stat_activity "
                    f"WHERE datname='{db}' AND pid<>pg_backend_pid()"],
                   capture_output=True)


def schema_cols():
    out = subprocess.run(["psql", PG + "/" + DB, "-qAt", "-c",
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


def portal_whole(arm, n, want):
    return {"sameCatalog": owners_of(arm, n) == want, "canaryPresent": canary_present(arm),
            "authzProbe": authz_probe(arm), "servesReads": status(arm.reads_url(0),
                                                                  arm.headers) == 200}


def main():
    src = Path(sys.argv[1])
    out = Path(sys.argv[2])
    n = sum(1 for line in (src / "catalog.ndjson").open() if '"component"' in line)
    arm = measure.Seikika()
    arm.log = open(out.with_suffix(".log"), "w")
    DUMP.mkdir(parents=True, exist_ok=True)
    dump_path = DUMP / f"{DB}.preupgrade.dump"
    procs = []
    result = {"arm": "seikika", "components": n, "canaryId": CANARY,
              "oldVersion": binver(OLD), "newVersion": binver(NEW),
              "oldBinary": OLD, "newBinary": NEW}
    try:
        # 1. OLD binary (the version we roll back to): fresh database, full catalog, runtime canary.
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
        before = schema_cols()
        result["baseline"] = portal_whole(arm, n, want)

        # 2. Pre-upgrade backup, then stop the old binary so the new one can bind the port.
        result["dbDataBytes"] = int(subprocess.run(
            [pg_bin("psql"), PG + "/postgres", "-qAt", "-c", f"SELECT pg_database_size('{DB}')"],
            capture_output=True, text=True, check=True).stdout.strip())
        result["dumpBytes"] = dump_db(DB, dump_path)
        result["preUpgradeStopS"] = stop_clean(procs.pop())

        # 3. Upgrade to the NEW binary. Naive first; if the authorization model genuinely changed in
        #    the span, fall back to the documented restart with SEIKIKA_REPLACES_POLICY.
        use(NEW)
        procs.append(arm.start(src, fresh=False))
        if not wait(arm.ready, 120, procs[-1]):
            up_hash = active_policy(arm.log.name)
            result["upgradeRequiredReplacesPolicy"] = True
            stop_clean(procs.pop())
            use(NEW, replaces_policy=up_hash)
            procs.append(arm.start(src, fresh=False))
        else:
            result["upgradeRequiredReplacesPolicy"] = False
        if not wait(arm.ready, 300, procs[-1]) or not wait(lambda: arm.loaded(n), 900):
            raise SystemExit("new: upgrade did not come ready")
        upgraded = schema_cols()
        result["oldSchemaCols"] = len(before)
        result["upgradedSchemaCols"] = len(upgraded)
        result["schemaGrewOnUpgrade"] = len(upgraded - before)
        result["upgradedToNew"] = portal_whole(arm, n, want)
        upgrade_stop_s = stop_clean(procs.pop())

        # 4. IN-PLACE DOWNGRADE: put the old binary back on the UPGRADED database, no restore. Try it
        #    two ways, to separate the policy guard from whether the newer schema (migration 0011)
        #    stops an older binary:
        #    (a) nothing extra; (b) authorizing the policy replacement with SEIKIKA_REPLACES_POLICY.
        #    If (a) stalls but (b) comes ready, the policy guard was the only blocker and 0011 does not
        #    stop the old binary. If (b) also stalls, the newer schema is a real blocker.
        use(OLD)
        t0 = time.monotonic()
        procs.append(arm.start(src, fresh=False))
        novar_ready = wait(arm.ready, 90, procs[-1])
        dg_hash = active_policy(arm.log.name)
        result["inPlaceDowngradeNoVar"] = {
            "becameReady": novar_ready,
            "readyS": round(time.monotonic() - t0, 2) if novar_ready else None,
            "catalog": portal_whole(arm, n, want) if novar_ready else None,
            "policyWarning": dg_hash is not None}
        stop_clean(procs.pop())
        use(OLD, replaces_policy=dg_hash)
        t0 = time.monotonic()
        procs.append(arm.start(src, fresh=False))
        var_ready = wait(arm.ready, 90, procs[-1])
        result["inPlaceDowngradeWithVar"] = {
            "replacesPolicy": dg_hash,
            "becameReady": var_ready,
            "readyS": round(time.monotonic() - t0, 2) if var_ready else None,
            "catalog": portal_whole(arm, n, want) if var_ready else None}
        stop_clean(procs.pop())

        # 5. RESTORE-FROM-BACKUP: restore the pre-upgrade dump and start the old binary on it.
        t0 = time.monotonic()
        kill_connections(DB)
        restore_db(DB, dump_path)
        use(OLD)  # no SEIKIKA_REPLACES_POLICY: the restored dump carries the old policy
        procs.append(arm.start(src, fresh=False))
        restore_ready = wait(arm.ready, 300, procs[-1])
        result["restore"] = {
            "upgradeStopS": upgrade_stop_s,
            "readyS": round(time.monotonic() - t0, 2) if restore_ready else None,
            "cameReadyWithoutVar": restore_ready}
        if not restore_ready:
            raise SystemExit("old: did not come ready after restore")
        readable = wait(lambda: arm.loaded(n), 900)
        result["restore"]["downtimeS"] = round(time.monotonic() - t0, 2)
        result["restore"]["catalog"] = portal_whole(arm, n, want)
        result["restore"]["schemaRevertedToOld"] = schema_cols() == before
        result["rolledBackOk"] = bool(restore_ready and readable
                                      and all(result["restore"]["catalog"].values()))
    finally:
        for p in procs:
            kill_tree(p.pid)
            p.wait()
    out.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
