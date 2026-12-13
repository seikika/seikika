import re


def _valid_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def decide(row):
    """Check recovery of one export at a fresh destination."""
    if not isinstance(row, dict):
        return "unknown"

    restored = row.get("restored")
    if restored is False:
        return "fail"
    if restored is not True:
        return "unknown"

    original = row.get("original")
    readback = row.get("readback")
    if not (_valid_digest(original) and _valid_digest(readback)):
        return "unknown"
    return "pass" if original == readback else "fail"
