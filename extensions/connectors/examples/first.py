"""A connector for examples/connector-scaffold/portal. Read the configured seed."""

import json
import os

from seikika_connector import RecordKind, serve

seed = json.loads(os.environ.get("SEIKIKA_CONNECTOR_CONFIG", "{}")).get("seed", "alpha")
items = {f"example:{seed}": {"id": seed, "title": f"Example {seed}"}}
serve("example", "0.1.0", {"example-item": RecordKind(items.items, items.get)})
