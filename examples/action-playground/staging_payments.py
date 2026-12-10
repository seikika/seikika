"""Loopback staging payments service used by the operator recovery rehearsal."""

from contextlib import closing, contextmanager
from datetime import UTC, datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import sqlite3
from threading import Event, Thread
from urllib.parse import urlsplit


class Ledger:
    def __init__(self, path):
        self.path = path

    def connect(self):
        db = sqlite3.connect(self.path)
        db.row_factory = sqlite3.Row
        return db

    def initialize(self):
        with closing(self.connect()) as db:
            db.executescript("""
                CREATE TABLE accounts (name TEXT PRIMARY KEY, cents INTEGER NOT NULL CHECK (cents >= 0));
                INSERT INTO accounts VALUES ('reserve', 10000), ('payout', 0);
                CREATE TABLE transfers (
                    receipt INTEGER PRIMARY KEY, run_id TEXT NOT NULL, cents INTEGER NOT NULL,
                    idempotency_key TEXT UNIQUE, booked_at TEXT NOT NULL
                );
                CREATE TABLE deliveries (delivery INTEGER PRIMARY KEY, run_id TEXT NOT NULL,
                    receipt INTEGER NOT NULL REFERENCES transfers(receipt), disposition TEXT NOT NULL);
            """)

    def transfer(self, run_id, cents, key):
        with closing(self.connect()) as db, db:
            db.execute("BEGIN IMMEDIATE")
            prior = db.execute("SELECT * FROM transfers WHERE idempotency_key = ?", (key,)).fetchone()
            if prior:
                if prior["cents"] != cents or prior["run_id"] != run_id:
                    raise ValueError("key already used for a different request")
                receipt, disposition = prior["receipt"], "deduplicated"
            else:
                changed = db.execute("UPDATE accounts SET cents = cents - ? WHERE name = 'reserve' AND cents >= ?",
                                     (cents, cents))
                if changed.rowcount != 1:
                    raise ValueError("insufficient funds")
                db.execute("UPDATE accounts SET cents = cents + ? WHERE name = 'payout'", (cents,))
                inserted = db.execute("INSERT INTO transfers (run_id,cents,idempotency_key,booked_at) VALUES (?,?,?,?)",
                                      (run_id, cents, key, datetime.now(UTC).isoformat()))
                receipt, disposition = inserted.lastrowid, "applied"
            db.execute("INSERT INTO deliveries (run_id,receipt,disposition) VALUES (?,?,?)",
                       (run_id, receipt, disposition))
            return {"receipt": receipt, "disposition": disposition}

    def read(self, path):
        with closing(self.connect()) as db:
            if path == "/balances":
                return {r["name"]: r["cents"] for r in db.execute("SELECT * FROM accounts")}
            if path == "/transfers":
                return [dict(r) for r in db.execute("SELECT * FROM transfers ORDER BY receipt")]
            if path == "/deliveries":
                return [dict(r) for r in db.execute("SELECT * FROM deliveries ORDER BY delivery")]
            if path.startswith("/runs/"):
                run_id = path.removeprefix("/runs/")
                transfers = db.execute("SELECT * FROM transfers WHERE run_id = ? ORDER BY receipt", (run_id,))
                deliveries = db.execute("SELECT * FROM deliveries WHERE run_id = ? ORDER BY delivery", (run_id,))
                return {"transfers": [dict(r) for r in transfers], "deliveries": [dict(r) for r in deliveries]}
        return None

    def copy_to(self, path):
        other = Ledger(path)
        with closing(self.connect()) as src, closing(other.connect()) as dest:
            src.backup(dest)
        return other


@contextmanager
def serve_ledger(ledger, keyed, hold_response=False):
    committed = Event()
    drop_response = Event()

    class Handler(BaseHTTPRequestHandler):
        def reply(self, status, body):
            data = json.dumps(body).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            path = urlsplit(self.path).path
            if path == "/contract":
                result = {"currency": "staging USD cents", "source": "reserve", "destination": "payout",
                          "idempotency": "Idempotency-Key equals Seikika run ID; retained with the transfer"
                                         if keyed else "unsupported; run ID is audit metadata only"}
            else:
                result = ledger.read(path)
            self.reply(404 if result is None else 200, result)

        def do_POST(self):
            if self.path != "/transfers":
                self.reply(404, {})
                return
            run_id = self.headers.get("X-Seikika-Run")
            key = self.headers.get("Idempotency-Key")
            if not run_id or (keyed and key != run_id) or (not keyed and key is not None):
                self.reply(400, {"error": "request does not match the staging receiver contract"})
                return
            try:
                size = int(self.headers["Content-Length"])
                if not 1 <= size <= 8:
                    raise ValueError("supply a positive payment amount in cents")
                cents = int(self.rfile.read(size))
                if cents <= 0:
                    raise ValueError("supply a positive payment amount in cents")
                result = ledger.transfer(run_id, cents, key)
            except (TypeError, ValueError) as error:
                self.reply(409, {"error": str(error)})
                return
            committed.set()
            if hold_response:
                # No response bytes are sent. Release the orphaned curl after the server dies.
                drop_response.wait()
                self.close_connection = True
            else:
                self.reply(200, result)

        def log_message(self, *_args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}", committed, drop_response
        finally:
            drop_response.set()
            server.shutdown()
            thread.join()
