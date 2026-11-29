"""Calibrate two benchmark proposals against controlled differences in checkout behavior."""

import argparse
import hashlib
import io
import json
import sqlite3
import statistics
import tempfile
import time
from pathlib import Path
from wsgiref.util import setup_testing_defaults

from checkout import application, initialize


HERE = Path(__file__).resolve().parent
CONTROLS = ("slow-working", "fast-broken", "fast-working")
CART = b'{"items":[{"sku":"notebook","quantity":2},{"sku":"pen","quantity":1}]}'
EXPECTED_LINES = [("notebook", 2, 1200), ("pen", 1, 500)]
TOTAL_CENTS = 2900
BUDGET_MS = 400
ATTEMPTS = 3


def probe(variant, database):
    initialize(database)
    submit = application(variant, database)
    environ = {}
    setup_testing_defaults(environ)
    environ.update(
        {
            "REQUEST_METHOD": "POST",
            "PATH_INFO": "/orders",
            "CONTENT_TYPE": "application/json",
            "CONTENT_LENGTH": str(len(CART)),
            "wsgi.input": io.BytesIO(CART),
        }
    )
    response = {}

    def start_response(status, _headers):
        response["status"] = status

    start = time.monotonic_ns()
    body = b"".join(submit(environ, start_response))
    elapsed_ns = time.monotonic_ns() - start
    receipt = json.loads(body)
    # Open a second connection after the response so uncommitted writes cannot pass.
    with sqlite3.connect(database) as db:
        rows = db.execute("SELECT id, total_cents FROM orders ORDER BY id").fetchall()
        lines = db.execute(
            "SELECT sku, quantity, unit_cents FROM lines WHERE order_id = ? ORDER BY sku",
            (receipt.get("order_id"),),
        ).fetchall()
    correct = (
        response["status"] == "201 Created"
        and isinstance(receipt.get("order_id"), int)
        and receipt.get("total_cents") == TOTAL_CENTS
        and rows == [(receipt["order_id"], TOTAL_CENTS)]
        and lines == EXPECTED_LINES
    )
    return {
        "status": response["status"],
        "receipt": receipt,
        "orderRows": rows,
        "lineRows": lines,
        "correct": correct,
        "elapsedNs": elapsed_ns,
    }


def calibrate(proposals_path):
    report_bytes = (HERE / "saved-report.json").read_bytes()
    saved = json.loads(report_bytes)
    score = saved["categories"]["performance"]["score"] * 100
    report_pass = score >= 90
    controls = {}
    with tempfile.TemporaryDirectory() as folder:
        for variant in CONTROLS:
            runs = [
                probe(variant, Path(folder) / f"{variant}-{n}.sqlite")
                for n in range(ATTEMPTS)
            ]
            median_ns = statistics.median(run["elapsedNs"] for run in runs)
            controls[variant] = {
                "attempts": runs,
                "medianMs": median_ns / 1_000_000,
                "allOrdersCorrect": all(run["correct"] for run in runs),
                "withinBudget": median_ns <= BUDGET_MS * 1_000_000,
            }

    decisions = {
        "supplied-report": dict.fromkeys(CONTROLS, report_pass),
        "checkout-probe": {
            name: r["allOrdersCorrect"] and r["withinBudget"]
            for name, r in controls.items()
        },
    }
    proposals = []
    for proposal in json.loads(proposals_path.read_text()):
        if set(proposal["expected"]) != set(CONTROLS) or not all(
            isinstance(value, bool) for value in proposal["expected"].values()
        ):
            raise ValueError(
                f"{proposal['id']}: expected must classify all three controls"
            )
        observed = decisions[proposal["measurement"]]
        matches = {
            name: observed[name] == proposal["expected"][name] for name in CONTROLS
        }
        proposals.append(
            {
                "id": proposal["id"],
                "expected": proposal["expected"],
                "observed": observed,
                "matches": matches,
                "matchesAllControls": all(matches.values()),
            }
        )
    checks = {
        "savedReportAcceptsBothBadControls": all(
            decisions["supplied-report"][name]
            for name in ("slow-working", "fast-broken")
        ),
        "workingFastAccepted": decisions["checkout-probe"]["fast-working"],
        "slowWorkingFailsOnlyOnTime": controls["slow-working"]["allOrdersCorrect"]
        and not controls["slow-working"]["withinBudget"],
        "fastBrokenFailsOnlyOnBehavior": controls["fast-broken"]["withinBudget"]
        and not controls["fast-broken"]["allOrdersCorrect"],
    }
    if not proposals or len({p["id"] for p in proposals}) != len(proposals):
        raise ValueError("Expected a nonempty list of proposals with unique IDs")
    return {
        "protocolSha256": hashlib.sha256(proposals_path.read_bytes()).hexdigest(),
        "kind": "benchmark-authoring-calibration",
        "savedReport": {
            "synthetic": True,
            "score": score,
            "budget": 90,
            "sha256": hashlib.sha256(report_bytes).hexdigest(),
        },
        "budgetMs": BUDGET_MS,
        "controls": controls,
        "proposals": proposals,
        "checks": checks,
        "calibrationPassed": all(checks.values()),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        "--output",
        type=Path,
        help="Write JSON to this path instead of stdout.",
    )
    parser.add_argument(
        "--proposals",
        type=Path,
        default=HERE / "proposals.json",
        help="Compare the measurement and expected decisions in an alternate proposal file.",
    )
    args = parser.parse_args()
    result = calibrate(args.proposals)
    encoded = json.dumps(result, indent=2) + "\n"
    if args.out is None:
        print(encoded, end="")
    else:
        args.out.write_text(encoded)
    raise SystemExit(0 if result["calibrationPassed"] else 1)
