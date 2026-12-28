"""Conformance source with an interrupted scan and a deletion."""

from seikika_connector import DELETED, RecordKind, serve


def broken():
    yield "item:first", {"title": "first"}
    raise ValueError("private diagnostic")


def changed():
    yield "item:kept", {"title": "kept"}
    yield "item:gone", DELETED


serve(
    "catalog",
    "0.1.0",
    {
        "empty": RecordKind(lambda: []),
        "broken": RecordKind(broken),
        "changed": RecordKind(changed, dict(changed()).get),
    },
)
