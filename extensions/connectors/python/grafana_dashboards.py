"""Read one configured Grafana dashboard using the Seikika connector SDK."""

import json
import re
from http.client import HTTPConnection, HTTPSConnection
from urllib.parse import urlsplit

from seikika_connector import ConnectorError, RecordKind, read_config, serve


def main():
    config = read_config()
    uid = config["uid"]
    base = urlsplit(config["url"])
    if (
        base.scheme not in ("http", "https")
        or not base.hostname
        or base.username is not None
        or base.query
        or base.fragment
        or not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", uid)
    ):
        raise ValueError("expected a Grafana base URL and dashboard UID")
    external_id = f"grafana:{uid}"

    def lookup(requested):
        if requested != external_id:
            return None
        client = HTTPSConnection if base.scheme == "https" else HTTPConnection
        conn = client(base.hostname, base.port, timeout=5)
        try:
            conn.request("GET", f"{base.path.rstrip('/')}/api/dashboards/uid/{uid}")
            response = conn.getresponse()
            if response.status == 404:
                return None
            if response.status != 200:
                raise ConnectorError(
                    "upstream",
                    f"Grafana returned HTTP {response.status}",
                    retry_after=5 if response.status == 503 else None,
                )
            dashboard = json.load(response)["dashboard"]
            if dashboard.get("uid") != uid or not isinstance(
                dashboard.get("title"), str
            ):
                raise ConnectorError("upstream", "invalid Grafana dashboard")
            return {"uid": uid, "title": dashboard["title"]}
        finally:
            conn.close()

    def scan():
        data = lookup(external_id)
        if data is not None:
            yield external_id, data

    serve("grafana-dashboards", "0.1.0", {"dashboard": RecordKind(scan, lookup)})


if __name__ == "__main__":
    main()
