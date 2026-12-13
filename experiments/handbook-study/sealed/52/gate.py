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


def _provisional(views):
    if not isinstance(views, dict):
        return "unknown"

    expected = {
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
        for field, required in expected.items():
            value = view.get(field)
            if type(value) is not bool:
                missing = True
            elif value is not required:
                return "fail"
    return "unknown" if missing else "pass"


def _accessibility(review):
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
        _provisional(row.get("views")),
        _accessibility(row.get("review")),
    )
    if "fail" in results:
        return "fail"
    return "unknown" if "unknown" in results else "pass"
