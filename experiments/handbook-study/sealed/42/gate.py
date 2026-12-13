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


def decide(row):
    """Require recovery and current ownership, preserving any known breach."""
    if not isinstance(row, dict):
        return "unknown"
    checks = (_recovery(row.get("original"), row.get("restore")),
              _ownership(row.get("team")))
    if "fail" in checks:
        return "fail"
    return "unknown" if "unknown" in checks else "pass"
