#!/usr/bin/env python3
"""A Seikika store adapter (protocol 1) that keeps a portal's inputs in one SQLite file.

Run by `seikika serve --store-command "python3 sqlite_store.py <database>"`. It reads one JSON
request per line on stdin and writes one JSON answer per line on stdout; see
crates/seikika-store/src/exec.rs for the protocol. Every write is one SQLite transaction, so a
crash between requests loses nothing that was answered.
"""

import json
import os
import sqlite3
import sys
import uuid

SCHEMA = """
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS records (
  connector TEXT NOT NULL, kind TEXT NOT NULL, external_id TEXT NOT NULL,
  data TEXT NOT NULL, observed_at TEXT,
  PRIMARY KEY (connector, kind, external_id));
CREATE TABLE IF NOT EXISTS native (
  entity TEXT NOT NULL, field TEXT NOT NULL, revision INTEGER NOT NULL, value TEXT NOT NULL,
  author TEXT, at TEXT, reason TEXT, PRIMARY KEY (entity, field));
"""


def open_db(path):
    db = sqlite3.connect(path, isolation_level=None)
    db.execute("PRAGMA journal_mode=WAL")
    db.executescript(SCHEMA)
    db.execute("INSERT OR IGNORE INTO meta VALUES ('version', '0')")
    db.execute("INSERT OR IGNORE INTO meta VALUES ('epoch', ?)", (f"sqlite-{uuid.uuid4()}",))
    return db


def meta(db, key):
    return db.execute("SELECT value FROM meta WHERE key = ?", (key,)).fetchone()[0]


def bump(db):
    version = int(meta(db, "version")) + 1
    db.execute("UPDATE meta SET value = ? WHERE key = 'version'", (str(version),))
    return version


class Conflict(Exception):
    pass


def apply(db, request):
    connector = request["connector"]
    for change in request.get("changes", []):
        key = (connector, change["kind"], change["externalId"])
        if change["op"] == "upsert":
            db.execute(
                "INSERT INTO records VALUES (?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET"
                " data = excluded.data, observed_at = excluded.observed_at",
                (*key, json.dumps(change.get("data")), change.get("observedAt")),
            )
        elif change["op"] == "delete":
            db.execute(
                "DELETE FROM records WHERE connector = ? AND kind = ? AND external_id = ?", key
            )
    return {"version": bump(db)}


def put_native(db, request):
    pending = {}
    for value in request.get("values", []):
        key = (value["entity"], value["field"])
        if key in pending:
            current = pending[key]["revision"]
        else:
            row = db.execute(
                "SELECT revision FROM native WHERE entity = ? AND field = ?", key
            ).fetchone()
            current = row[0] if row else 0
        wanted = value.get("revision") or 0
        if wanted not in (0, current + 1):
            raise Conflict(f"{key[0]}.{key[1]}: expected revision {current + 1}, got {wanted}")
        pending[key] = dict(value, revision=current + 1)
    for (entity, field), v in pending.items():
        db.execute(
            "INSERT OR REPLACE INTO native VALUES (?, ?, ?, ?, ?, ?, ?)",
            (entity, field, v["revision"], json.dumps(v.get("value")),
             v.get("author"), v.get("at"), v.get("reason")),
        )
    return {"version": bump(db)}


def snapshot(db):
    db.execute("BEGIN")
    try:
        records = [
            {"connector": c, "kind": k, "externalId": i, "data": json.loads(d), "observedAt": o}
            for c, k, i, d, o in db.execute("SELECT * FROM records")
        ]
        native = [
            {"entity": e, "field": f, "revision": r, "value": json.loads(v),
             "author": a, "at": t, "reason": why}
            for e, f, r, v, a, t, why in db.execute("SELECT * FROM native")
        ]
        version = int(meta(db, "version"))
    finally:
        db.execute("COMMIT")
    return {"version": version, "records": records, "native": native}


def handle(db, request):
    op = request.get("op")
    if op == "hello":
        return {"protocol": 1, "name": "sqlite"}
    if op == "version":
        return {"version": int(meta(db, "version"))}
    if op == "epoch":
        return {"epoch": meta(db, "epoch")}
    if op == "snapshot":
        return snapshot(db)
    if op in ("apply", "put_native"):
        db.execute("BEGIN IMMEDIATE")
        try:
            answer = (apply if op == "apply" else put_native)(db, request)
        except Exception:
            db.execute("ROLLBACK")
            raise
        db.execute("COMMIT")
        return answer
    return {"error": f"unknown op {op!r}"}


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: sqlite_store.py <database>")
    db = open_db(os.path.abspath(sys.argv[1]))
    for line in sys.stdin:
        if not line.strip():
            continue
        try:
            answer = handle(db, json.loads(line))
        except Conflict as e:
            answer = {"conflict": str(e)}
        except Exception as e:  # every failure must answer, never hang the store
            answer = {"error": f"{type(e).__name__}: {e}"}
        sys.stdout.write(json.dumps(answer) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
