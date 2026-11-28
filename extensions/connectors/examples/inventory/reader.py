#!/usr/bin/env python3
"""Read the synthetic inventory API used by this pilot."""

import json
import os
import re
from http.client import HTTPConnection
from urllib.parse import urlencode, urlsplit

from seikika_connector import ConnectorError, RecordKind, serve


def main():
    config = json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"])
    base = urlsplit(config["url"])
    if base.scheme != "http" or base.hostname != "127.0.0.1" or not base.port:
        raise ValueError("this pilot needs a loopback fixture URL")

    def read(path, allow_missing=False):
        token = config.get("token")
        if not token:
            raise ConnectorError("configuration", "inventory token is missing")
        connection = HTTPConnection(base.hostname, base.port, timeout=2)
        try:
            connection.request(
                "GET", path, headers={"Authorization": f"Bearer {token}"}
            )
            reply = connection.getresponse()
            if allow_missing and reply.status == 404:
                return None
            if reply.status != 200:
                code = "permission" if reply.status in (401, 403) else "upstream"
                raise ConnectorError(code, f"inventory returned HTTP {reply.status}")
            return json.load(reply)
        except TimeoutError:
            raise ConnectorError("timeout", "inventory read timed out") from None
        finally:
            connection.close()

    def scan():
        cursor = None
        seen = set()
        for _ in range(100):
            path = "/services"
            if cursor is not None:
                path += "?" + urlencode({"cursor": cursor})
            page = read(path)
            for row in page["items"]:
                yield "inventory:" + row["id"], row
            cursor = page["next"]
            if cursor is None:
                return
            if not isinstance(cursor, str) or cursor in seen:
                raise ConnectorError(
                    "pagination", "inventory returned an invalid cursor"
                )
            seen.add(cursor)
        raise ConnectorError("limit", "inventory scan exceeded 100 pages")

    def lookup(external_id):
        match = re.fullmatch(r"inventory:(svc-[0-9]+)", external_id)
        if not match:
            return None
        row = read("/services/" + match[1], allow_missing=True)
        if row is not None and row["id"] != match[1]:
            raise ConnectorError("upstream", "inventory returned the wrong service")
        return row

    serve("inventory", "0.1.0", {"service": RecordKind(scan, lookup)})


if __name__ == "__main__":
    main()
