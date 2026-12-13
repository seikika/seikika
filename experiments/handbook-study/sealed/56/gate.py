import re


def _valid_digest(value):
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
    if not (_valid_digest(original) and _valid_digest(readback)):
        return "unknown"
    return "pass" if original == readback else "fail"


def _valid_count(value):
    return type(value) is int and value >= 0


def _ownership(team):
    if not isinstance(team, dict) or team.get("roster") != "r2":
        return "unknown"
    failure = team.get("failure_route")
    evidence = team.get("evidence_route")
    acknowledgments = team.get("acknowledgments")
    conflicts = team.get("conflicts")

    if failure is False or evidence is False:
        return "fail"
    if _valid_count(acknowledgments) and acknowledgments == 0:
        return "fail"
    if _valid_count(conflicts) and conflicts > 0:
        return "fail"
    if failure is not True or evidence is not True:
        return "unknown"
    if not (_valid_count(acknowledgments) and _valid_count(conflicts)):
        return "unknown"
    return "pass"


def _panel(view):
    if not isinstance(view, dict):
        return "unknown"
    expected = {
        "affected_bronze": True,
        "control_bronze": True,
        "affected_inline_provisional": True,
        "control_inline_provisional": False,
    }
    result = "pass"
    for field, required in expected.items():
        observed = view.get(field)
        if type(observed) is not bool:
            result = "unknown"
        elif observed != required:
            return "fail"
    return result


def _review(review):
    if not isinstance(review, dict):
        return "unknown"
    if review.get("by") != "access2" or review.get("edition") != "next":
        return "unknown"
    decision = review.get("decision")
    if decision == "accept":
        return "pass"
    if decision == "object":
        return "fail"
    return "unknown"


def decide(row):
    if not isinstance(row, dict):
        return "unknown"
    views = row.get("views")
    if not isinstance(views, dict):
        views = {}
    checks = (
        _recovery(row.get("original"), row.get("restore")),
        _ownership(row.get("team")),
        _panel(views.get("390")),
        _panel(views.get("1280")),
        _review(row.get("review")),
    )
    if "fail" in checks:
        return "fail"
    return "unknown" if "unknown" in checks else "pass"
