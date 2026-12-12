"""JSON records, field access and type-sensitive comparisons shared by the bundle."""
from hashlib import sha256
import json
from pathlib import Path


class DataError(ValueError):
    pass


def unique_keys(pairs):
    data = {}
    for key, value in pairs:
        if key in data:
            raise DataError(f"duplicate key {key!r}")
        data[key] = value
    return data


def read_json(path):
    def invalid_number(value):
        raise DataError(f"invalid JSON number {value}")

    try:
        return json.loads(Path(path).read_text(), object_pairs_hook=unique_keys,
                          parse_constant=invalid_number)
    except (OSError, ValueError) as err:
        raise DataError(f"{path}: {err}") from err


def field_type(value, expected):
    import math
    if expected == "number":
        return type(value) is int or (type(value) is float and math.isfinite(value))
    return type(value) is {"integer": int, "boolean": bool, "string": str}[expected]


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def object_digest(obj):
    data = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                      allow_nan=False).encode("utf-8")
    return "sha256:" + sha256(data).hexdigest()
