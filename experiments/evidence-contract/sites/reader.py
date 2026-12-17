"""One pipeline job. Plans and public keys come from the controller."""

import hashlib
import json
import os
import signal
import sqlite3
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from implementations.python import compact, respond, unique

config = json.loads(Path("config.json").read_text())
index = config["index"]


def verify(position, packet):
    request = {
        "op": "read",
        "plan": config["plans"][position],
        "policy": config["policy"],
        "packets": [packet],
    }
    try:
        body = json.loads(respond(request)["bodies"][0])
        row = body["rows"][0]
        material = compact([body["extensions"]["observation"], row["at"], row["value"]])
        pin = hashlib.sha256(material.encode()).hexdigest()
        if row["at"] == body["captured"] and pin == config["pins"][position]:
            return row["value"]
    except (ValueError, TypeError, KeyError):
        pass
    return None


def accept(db, packet):
    if index is None:
        return "read"
    if verify(index, packet) is None:
        return "rejected"
    with db:
        db.execute("BEGIN IMMEDIATE")
        prior = db.execute("SELECT payload FROM log WHERE pos=?", (index,)).fetchone()
        if prior:
            return (
                "retry"
                if json.loads(prior[0])["body"] == packet["body"]
                else "conflict"
            )
        if db.execute("SELECT count(*) FROM log").fetchone()[0] != index:
            return "gap"
        db.execute("INSERT INTO log VALUES (?,?)", (index, json.dumps(packet)))
        if config["crash"] == "before":
            os.kill(os.getpid(), signal.SIGKILL)
    if config["crash"] == "after":
        os.kill(os.getpid(), signal.SIGKILL)
    return "accepted"


db = sqlite3.connect("journal.db")
db.execute(
    "CREATE TABLE IF NOT EXISTS log(pos INTEGER PRIMARY KEY, payload TEXT NOT NULL)"
)
status = accept(db, json.load(sys.stdin, object_pairs_hook=unique))
rows = db.execute("SELECT pos, payload FROM log ORDER BY pos")
values = [verify(pos, json.loads(payload)) for pos, payload in rows]
db.close()
decisions = [
    "unknown" if value is None else "pass" if value >= config["threshold"] else "fail"
    for value in values
]
print(json.dumps({"status": status, "values": values, "decisions": decisions}))
