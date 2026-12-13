import re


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
    for digest in (original, readback):
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            return "unknown"
    return "pass" if original == readback else "fail"


def _ownership(team):
    if not isinstance(team, dict) or team.get("roster") != "r2":
        return "unknown"

    routes = (team.get("failure_route"), team.get("evidence_route"))
    if any(route is False for route in routes):
        return "fail"

    missing = any(route is not True for route in routes)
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
