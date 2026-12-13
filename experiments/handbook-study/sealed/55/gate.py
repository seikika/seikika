import re


def _valid_digest(value):
    return type(value) is str and re.fullmatch(r"[0-9a-f]{64}", value) is not None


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
    if failure is True and evidence is True and acknowledgments and conflicts == 0:
        return "pass"
    return "unknown"


_BRONZE = {
    "affected_bronze": True,
    "control_bronze": True,
    "affected_inline_provisional": True,
    "control_inline_provisional": False,
}


def _panel(views):
    if not isinstance(views, dict):
        return "unknown"
    result = "pass"
    for width in ("390", "1280"):
        view = views.get(width)
        if not isinstance(view, dict):
            result = "unknown"
            continue
        for field, expected in _BRONZE.items():
            observed = view.get(field)
            if type(observed) is not bool:
                result = "unknown"
            elif observed is not expected:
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
    """Any known breach blocks release, even with other evidence pending."""
    if not isinstance(row, dict):
        return "unknown"
    checks = (
        _recovery(row.get("original"), row.get("restore")),
        _ownership(row.get("team")),
        _panel(row.get("views")),
        _accessibility(row.get("review")),
    )
    if "fail" in checks:
        return "fail"
    return "unknown" if "unknown" in checks else "pass"
