def decide(facts):
    """Prevent dropped work. Confirm who accepts missing evidence cases.
    Check evidence scope and provider changes separately.
    """
    failed, unknown = [], []
    for key in ("failure_route", "evidence_route"):
        value = facts.get(key)
        if value is False:
            failed.append(key)
        elif value is not True:
            unknown.append(key)

    for key in ("acknowledgments", "conflicts"):
        count = facts.get(key)
        if type(count) is not int or count < 0:
            unknown.append(key)
        elif key == "acknowledgments" and count < 1:
            failed.append(key)
        elif key == "conflicts" and count != 0:
            failed.append(key)

    if failed:
        return "fail", f"Failed {failed}, unknown {unknown}"
    if unknown:
        return "unknown", ", ".join(unknown)
    return "pass", "Observed fields pass."
