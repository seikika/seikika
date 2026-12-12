def decide(facts):
    """Prevent misleading triage. Verify reading order with a screen reader.
    Check evidence scope and provider changes separately.
    """
    failed, unknown = [], []
    for key in ("visible", "readable"):
        value = facts.get(key)
        if value is False:
            failed.append(key)
        elif value is not True:
            unknown.append(key)

    for key in ("missing", "contradictions"):
        count = facts.get(key)
        if type(count) is not int or count < 0:
            unknown.append(key)
        elif key == "missing" and count < 1:
            failed.append(key)
        elif key == "contradictions" and count != 0:
            failed.append(key)

    if failed:
        return "fail", f"Failed {failed}, unknown {unknown}"
    if unknown:
        return "unknown", ", ".join(unknown)
    return "pass", "Observed fields pass."
