def decide(facts):
    """Avoid false coverage claims. Compare executed and declared test targets.
    Check evidence scope and provider changes separately.
    """
    failed, unknown = [], []
    for key in ("finished", "same_target"):
        value = facts.get(key)
        if value is False:
            failed.append(key)
        elif value is not True:
            unknown.append(key)

    for key in ("passed", "deselected"):
        count = facts.get(key)
        if type(count) is not int or count < 0:
            unknown.append(key)
        elif key == "passed" and count < 1:
            failed.append(key)
        elif key == "deselected" and count != 0:
            failed.append(key)

    if failed:
        return "fail", f"Failed {failed}, unknown {unknown}"
    if unknown:
        return "unknown", ", ".join(unknown)
    return "pass", "Observed fields pass."
