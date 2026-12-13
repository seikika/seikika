import re


def _valid_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def _recovery(row):
    restore = row.get("restore")
    if not isinstance(restore, dict):
        return "unknown"
    state = restore.get("state")
    if state == "refused":
        return "fail"
    if state != "complete":
        return "unknown"

    original = row.get("original")
    readback = restore.get("digest")
    if not (_valid_digest(original) and _valid_digest(readback)):
        return "unknown"
    return "pass" if original == readback else "fail"


def _ownership(team):
    if not isinstance(team, dict) or team.get("roster") != "r2":
        return "unknown"

    missing = False
    for key in ("failure_route", "evidence_route"):
        route = team.get(key)
        if route is False:
            return "fail"
        if route is not True:
            missing = True

    for key in ("acknowledgments", "conflicts"):
        count = team.get(key)
        if type(count) is not int or count < 0:
            missing = True
        elif (key == "acknowledgments" and count == 0) or (key == "conflicts" and count > 0):
            return "fail"
    return "unknown" if missing else "pass"


def decide(row):
    if not isinstance(row, dict):
        return "unknown"
    results = (_recovery(row), _ownership(row.get("team")))
    if "fail" in results:
        return "fail"
    return "unknown" if "unknown" in results else "pass"
