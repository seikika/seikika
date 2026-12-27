#!/usr/bin/env python3
"""Back up a loaded portal, lose its databases, and restore it — with a control that proves the
restored portal comes from the backup and not from files left on disk. Prints one JSON object.
Usage: backup.py <arm> <catalog-dir> <out.json>.

The operator question: what do you have to keep to bring a portal back, and does a database backup
actually carry the portal's state? To answer it honestly this run:

- writes a uniquely named canary record at runtime (Seikika), so the catalog holds state that is in
  no file and no generator output;
- runs a CONTROL: restart on empty databases with the catalog source removed. The portal check must
  FAIL. If it passed, the catalog was coming from disk, not the backup;
- then RESTORES from the dump and checks the portal and the canary come back.

What a backup is, for each product (neither is only the database):
- Seikika (connectors off, as here): the catalog is ingested over HTTP and lives only in the database;
  the portal directory (manifest, authz model) and the environment's secrets are also needed. On
  start Seikika recomputes derived state and republishes OpenFGA's tuples from the stored records
  (crates/seikika-api/src/state.rs, previous_tuples is None), so the dump needs to carry the records,
  not the derived tuples. One `pg_dump` of the records is enough for the catalog.
- Backstage: the catalog is read from the `file` location on start, so its database is a processed
  cache of that file; a backup must keep the catalog file and app-config (and secrets) as well as the
  plugin databases. This run restores the file for the restore phase and removes it for the control.

The authorization check is narrow on purpose: anonymous and forged-identity reads are refused and the
client token reads one entity, before and after. It does not exercise per-user visibility."""
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
from pathlib import Path

import measure
from measure import PG, digest, get, kill_tree, spread, wait

HOST, PORT, USER = "127.0.0.1", "54350", "postgres"
DUMP = Path(os.environ.get("WORK", "/tmp/bc")) / "backup"
CANARY = f"backup-canary-{secrets.token_hex(4)}"  # unique per run; in no file


def pg_bin(name):
    return str(Path("/usr/lib/postgresql/16/bin") / name)


def psql_val(sql):
    return subprocess.run([pg_bin("psql"), PG + "/postgres", "-qAt", "-c", sql],
                          capture_output=True, text=True, check=True).stdout.strip()


def databases(like):
    out = psql_val(f"SELECT datname FROM pg_database WHERE datname LIKE '{like}'")
    return out.split()


def db_data_bytes(dbs):
    return sum(int(psql_val(f"SELECT pg_database_size('{db}')")) for db in dbs)


def dump_db(db, path):
    subprocess.run([pg_bin("pg_dump"), "-Fc", "-h", HOST, "-p", PORT, "-U", USER,
                    "-d", db, "-f", str(path)], check=True, capture_output=True)
    return path.stat().st_size


def drop_create(db):
    subprocess.run([pg_bin("dropdb"), "-h", HOST, "-p", PORT, "-U", USER, "--if-exists", db],
                   check=True, capture_output=True)
    subprocess.run([pg_bin("createdb"), "-h", HOST, "-p", PORT, "-U", USER, db],
                   check=True, capture_output=True)


def restore_db(db, path):
    drop_create(db)
    subprocess.run([pg_bin("pg_restore"), "-h", HOST, "-p", PORT, "-U", USER, "-d", db,
                    "--no-owner", str(path)], check=True, capture_output=True)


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
    if arm.name != "seikika":
        return None
    return status(f"{arm.base}/v1/entities/component:{CANARY}", arm.headers) == 200


def authz_probe(arm):
    anon = status(arm.reads_url(0), {})
    forged = status(arm.reads_url(0), {"authorization": "Bearer tbx_not-a-real-token"})
    ok = status(arm.reads_url(0), arm.headers)
    return anon in (401, 403) and forged in (401, 403) and ok == 200


def portal_ok(arm, n, want):
    """The restored portal serves the whole catalog, the canary, and enforces the probe."""
    same = owners_of(arm, n) == want
    canary = canary_present(arm)
    authz = authz_probe(arm)
    return (same and authz and (canary is not False)), {
        "sameCatalog": same, "canaryPresent": canary, "authzProbe": authz}


def main():
    kind = {"seikika": measure.Seikika, "backstage": measure.Backstage}[sys.argv[1]]
    src = Path(sys.argv[2])
    out = Path(sys.argv[3])
    # Work on a copy so the control can remove the catalog file without touching the corpus.
    work = Path(tempfile.mkdtemp(prefix="backup-")) / "catalog"
    shutil.copytree(src, work)
    cat_file = work / "catalog.yaml"
    n = sum(1 for line in (work / "catalog.ndjson").open() if '"component"' in line)
    # The expected owner/component set. Seikika also ingests the canary (owner g0), so it belongs in
    # the set the restored portal must serve.
    pairs = []
    for line in (work / "catalog.ndjson").open():
        rec = json.loads(line)
        if rec["kind"] == "component":
            pairs.append(f"{rec['data']['owner']}/{rec['data']['name']}")
    if kind is measure.Seikika:
        pairs.append(f"g0/{CANARY}")
    want = digest(pairs)
    DUMP.mkdir(parents=True, exist_ok=True)
    arm = kind()
    arm.log = open(out.with_suffix(".log"), "w")
    procs = []
    result = {"arm": arm.name, "components": n, "canaryId": CANARY}
    try:
        # 1. A loaded portal with runtime-only state (the canary).
        procs.append(arm.start(work, fresh=True))
        if not wait(arm.ready, 300, procs[-1]):
            raise SystemExit(f"{arm.name}: not ready")
        arm.load(work)
        if not wait(lambda: arm.loaded(n), 900):
            raise SystemExit(f"{arm.name}: catalog never readable")
        if arm.name == "seikika":
            ingest_canary(arm)
            wait(lambda: canary_present(arm), 60)
        base_ok, result["baseline"] = portal_ok(arm, n, want)

        # 2. Back up every database the portal owns; record compressed and on-disk sizes.
        dbs = ["bench_seikika"] if arm.name == "seikika" else databases("backstage_plugin_%")
        result["databases"] = dbs
        result["dbDataBytes"] = db_data_bytes(dbs)
        t0 = time.monotonic()
        result["dumpBytes"] = sum(dump_db(db, DUMP / f"{db}.dump") for db in dbs)
        result["dumpS"] = round(time.monotonic() - t0, 2)
        kill_tree(procs[0].pid)
        procs[0].wait()
        procs.clear()

        # 3. CONTROL: empty databases, catalog source removed. The check MUST fail.
        for db in dbs:
            drop_create(db)
        moved = None
        if cat_file.exists():
            moved = cat_file.with_suffix(".yaml.hidden")
            cat_file.rename(moved)
        procs.append(arm.start(work, fresh=False))
        wait(arm.ready, 300, procs[-1])
        wait(lambda: arm.loaded(n), 30)  # give it a chance; it should not succeed
        control_ok, result["control"] = portal_ok(arm, n, want)
        result["controlDetectedLoss"] = not control_ok
        kill_tree(procs[0].pid)
        procs[0].wait()
        procs.clear()
        if moved:
            moved.rename(cat_file)

        # 4. RESTORE from the dump (Backstage also keeps its catalog file + config, part of its backup).
        t0 = time.monotonic()
        for db in dbs:
            restore_db(db, DUMP / f"{db}.dump")
        result["restoreS"] = round(time.monotonic() - t0, 2)
        t0 = time.monotonic()
        procs.append(arm.start(work, fresh=False))
        ready = wait(arm.ready, 300, procs[-1])
        result["readyAfterS"] = round(time.monotonic() - t0, 2) if ready else None
        if not wait(lambda: arm.loaded(n), 900):
            result["restoredOk"] = False
        restore_ok, result["afterRestore"] = portal_ok(arm, n, want)
        result["canarySurvived"] = canary_present(arm)
        result["restoredOk"] = bool(base_ok and result["controlDetectedLoss"] and restore_ok)
    finally:
        for p in procs:
            kill_tree(p.pid)
            p.wait()
        shutil.rmtree(work.parent, ignore_errors=True)
    out.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
