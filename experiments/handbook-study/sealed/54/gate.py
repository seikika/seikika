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


def _panel(views):
    if not isinstance(views, dict):
        return "unknown"

    required = {
        "affected_bronze": True,
        "control_bronze": True,
        "affected_inline_provisional": True,
        "control_inline_provisional": False,
    }
    missing = False
    for width in ("390", "1280"):
        view = views.get(width)
        if not isinstance(view, dict):
            missing = True
            continue
        for field, expected in required.items():
            value = view.get(field)
            if type(value) is not bool:
                missing = True
            elif value is not expected:
                return "fail"
    return "unknown" if missing else "pass"


def _review(review):
    if not isinstance(review, dict):
        return "unknown"
    if review.get("by") != "access2" or review.get("edition") != "next":
        return "unknown"
    decision = review.get("decision")
    if decision == "object":
        return "fail"
    return "pass" if decision == "accept" else "unknown"


def decide(row):
    if not isinstance(row, dict):
        return "unknown"
    results = (
        _recovery(row),
        _ownership(row.get("team")),
        _panel(row.get("views")),
        _review(row.get("review")),
    )
    if "fail" in results:
        return "fail"
    return "unknown" if "unknown" in results else "pass"
