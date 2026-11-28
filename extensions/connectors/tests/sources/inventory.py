"""Finite dashboard inventory used by the PostgreSQL reconciliation check."""

import json
import os

from seikika_connector import RecordKind, serve


def dashboards():
    count = json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"])["count"]
    for index in range(count):
        uid = f"sample-{index:04}"
        yield f"grafana:{uid}", {"uid": uid, "title": f"Inventory of {count}"}


serve("grafana-dashboards", "1", {"dashboard": RecordKind(dashboards)})
