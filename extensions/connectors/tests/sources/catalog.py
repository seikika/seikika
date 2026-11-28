"""Conformance source with two scan-only kinds, including an interrupted scan."""

from seikika_connector import RecordKind, serve


def broken():
    yield "item:first", {"title": "first"}
    raise ValueError("private diagnostic")


serve(
    "catalog", "0.1.0", {"empty": RecordKind(lambda: []), "broken": RecordKind(broken)}
)
