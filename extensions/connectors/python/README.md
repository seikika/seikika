# seikika-connector

This Python package connects a source to the Seikika box. Install it from the checkout using `python -m pip install /path/to/seikika/extensions/connectors/python`.

```python
from seikika_connector import RecordKind, serve

items = {"example:alpha": {"id": "alpha", "title": "Example alpha"}}
serve("example", "0.1.0", {"example-item": RecordKind(items.items, items.get)})
```

`RecordKind.scan` yields stable external ID and data pairs. Omit lookup for a scan-only kind. A lookup returns a data dictionary or `None` for a genuine miss. Raise `ConnectorError(code, message)` for a safe diagnostic. Give upstream reads a timeout. `serve` owns stdin and stdout until EOF. [Full author guide and protocol](../README.md)
