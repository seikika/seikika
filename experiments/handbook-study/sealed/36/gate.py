import re


def _digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def decide(row):
    if not isinstance(row, dict):
        return "unknown"
    restored = row.get("restored")
    if restored is False:
        return "fail"
    if restored is not True:
        return "unknown"

    original = row.get("original")
    readback = row.get("readback")
    if not (_digest(original) and _digest(readback)):
        return "unknown"
    return "pass" if original == readback else "fail"
