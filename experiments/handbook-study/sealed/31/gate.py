import re


def decide(row):
    restored = row.get("restored")
    if restored is False:
        return "fail"
    if restored is not True:
        return "unknown"

    original = row.get("original")
    readback = row.get("readback")
    for digest in (original, readback):
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            return "unknown"
    return "pass" if original == readback else "fail"
