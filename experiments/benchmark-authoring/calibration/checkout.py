"""Three local checkout controls sharing an HTTP interface and a real order ledger."""

import json
import sqlite3
import time


PRICES = {"notebook": 1200, "pen": 500}


def initialize(path):
    with sqlite3.connect(path) as db:
        db.executescript(
            """
            CREATE TABLE orders (id INTEGER PRIMARY KEY, total_cents INTEGER NOT NULL);
            CREATE TABLE lines (
                order_id INTEGER NOT NULL REFERENCES orders(id),
                sku TEXT NOT NULL, quantity INTEGER NOT NULL, unit_cents INTEGER NOT NULL
            );
            """
        )


def application(variant, path):
    """Return a WSGI application. Controls differ only in delay or persistence."""

    def checkout(environ, start_response):
        if environ["REQUEST_METHOD"] != "POST" or environ["PATH_INFO"] != "/orders":
            start_response("404 Not Found", [])
            return [b""]

        request = json.loads(environ["wsgi.input"].read(int(environ["CONTENT_LENGTH"])))
        items = [
            (item["sku"], item["quantity"], PRICES[item["sku"]])
            for item in request["items"]
        ]
        total = sum(quantity * price for _, quantity, price in items)
        if variant == "slow-working":
            time.sleep(0.8)

        with sqlite3.connect(path) as db:
            order_id = db.execute(
                "INSERT INTO orders(total_cents) VALUES (?)", (total,)
            ).lastrowid
            # The broken checkout acknowledges the complete order but drops the final line.
            persisted_items = items[:-1] if variant == "fast-broken" else items
            db.executemany(
                "INSERT INTO lines(order_id, sku, quantity, unit_cents) VALUES (?, ?, ?, ?)",
                [
                    (order_id, sku, quantity, price)
                    for sku, quantity, price in persisted_items
                ],
            )

        receipt = json.dumps({"order_id": order_id, "total_cents": total}).encode()
        start_response("201 Created", [("Content-Type", "application/json")])
        return [receipt]

    return checkout
