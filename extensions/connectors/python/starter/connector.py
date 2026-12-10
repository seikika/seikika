"""Read one configured item. Replace the dictionary with your source client."""

from seikika_connector import RecordKind, read_config, serve

seed = read_config().get("seed", "alpha")
items = {f"example:{seed}": {"id": seed, "title": f"Example {seed}"}}
serve("example", "1.0.0", {"example-item": RecordKind(items.items, items.get)})
