import re


def _digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def _recovery(original, restore):
    if not isinstance(restore, dict):
        return "unknown"
    state = restore.get("state")
    if state == "refused":
        return "fail"
    if state != "complete":
        return "unknown"

    readback = restore.get("digest")
    if not (_digest(original) and _digest(readback)):
        return "unknown"
    return "pass" if original == readback else "fail"


def _count(value):
    return value if type(value) is int and value >= 0 else None


def _ownership(team):
    if not isinstance(team, dict) or team.get("roster") != "r2":
        return "unknown"

    failure = team.get("failure_route")
    evidence = team.get("evidence_route")
    acknowledgments = _count(team.get("acknowledgments"))
    conflicts = _count(team.get("conflicts"))
    if failure is False or evidence is False or acknowledgments == 0 or conflicts:
        return "fail"
    if failure is True and evidence is True and acknowledgments is not None and conflicts == 0:
        return "pass"
    return "unknown"


def _panel(views):
    if not isinstance(views, dict):
        return "unknown"
    required = {
        "affected_bronze": True,
        "control_bronze": True,
        "affected_inline_provisional": True,
        "control_inline_provisional": False,
    }
    result = "pass"
    for width in ("390", "1280"):
        view = views.get(width)
        if not isinstance(view, dict):
            result = "unknown"
            continue
        for field, expected in required.items():
            value = view.get(field)
            if type(value) is not bool:
                result = "unknown"
            elif value is not expected:
                return "fail"
    return result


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
        _recovery(row.get("original"), row.get("restore")),
        _ownership(row.get("team")),
        _panel(row.get("views")),
        _accessibility(row.get("review")),
    )
    if "fail" in results:
        return "fail"
    return "unknown" if "unknown" in results else "pass"
