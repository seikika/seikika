def decide(facts):
    """Prevent disclosure. Check recipient permissions against every embedded field.
    Check evidence scope and provider changes separately.
    """
    failed, unknown = [], []
    for key in ("authorized", "retention_allowed"):
        value = facts.get(key)
        if value is False:
            failed.append(key)
        elif value is not True:
            unknown.append(key)

    for key in ("reviews", "private_fields"):
        count = facts.get(key)
        if type(count) is not int or count < 0:
            unknown.append(key)
        elif key == "reviews" and count < 1:
            failed.append(key)
        elif key == "private_fields" and count != 0:
            failed.append(key)

    if failed:
        return "fail", f"Failed {failed}, unknown {unknown}"
    if unknown:
        return "unknown", ", ".join(unknown)
    return "pass", "Observed fields pass."
