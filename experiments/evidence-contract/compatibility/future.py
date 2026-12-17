"""Independent candidate reader with stream states and precision metadata."""

import json
import re
import sys

MAX_BYTES = 32 * 1024 * 1024
TOKEN = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}")
TOKEN_FIELDS = {"scope", "portal", "connector", "issuer", "id", "attempt", "procedure"}
FIELDS = TOKEN_FIELDS | {
    "format",
    "requires",
    "extensions",
    "state",
    "task",
    "artifact",
    "observed",
    "records",
}
SCHEMES = {"git", "tree", "sql", "image", "window", "publication", "stream"}


def require(condition):
    if not condition:
        raise ValueError


def unique_object(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def integer(text):
    require(text != "-0" and len(text) <= 17)
    value = int(text)
    require(abs(value) <= 9007199254740991)
    return value


def reject_number(text):
    raise ValueError


def check_encoding(value, depth=0):
    # json.loads accepts unpaired surrogate escapes, including in object keys.
    if isinstance(value, str):
        value.encode("utf-8")
    elif isinstance(value, (dict, list)):
        require(depth < 48)
        if isinstance(value, dict):
            for key in value:
                key.encode("utf-8")
            value = value.values()
        for child in value:
            check_encoding(child, depth + 1)


def token(value):
    require(isinstance(value, str) and TOKEN.fullmatch(value))


def opaque(value):
    require(isinstance(value, str) and 1 <= len(value.encode("utf-8")) <= 1024)
    require(not re.search(r"[\x00-\x1f\x7f]", value))


def check_records(records, observed):
    require(type(observed) is int and observed > 0)
    require(isinstance(records, list) and records)
    seen = set()
    for row in records:
        require(isinstance(row, dict))
        require(row.keys() == {"kind", "externalId", "observed", "data"})
        token(row["kind"])
        opaque(row["externalId"])
        require(type(row["observed"]) is int and 0 < row["observed"] <= observed)
        require(isinstance(row["data"], dict))
        identity = (row["kind"], row["externalId"])
        require(identity not in seen)
        seen.add(identity)


def check_packet(packet):
    require(isinstance(packet, dict))
    require(isinstance(packet.get("format"), str) and packet["format"])
    if packet["format"] != "seikika.observations/1":
        return "unsupported"

    require(packet.keys() == FIELDS)
    for name in TOKEN_FIELDS:
        token(packet[name])
    for name in ("task", "artifact"):
        digest = packet[name]
        require(isinstance(digest, str) and re.fullmatch(r"[0-9a-f]{64}", digest))
    state = packet["state"]
    require(isinstance(state, dict) and state.keys() == {"scheme", "value"})
    token(state["scheme"])
    opaque(state["value"])
    check_records(packet["records"], packet["observed"])

    extensions = packet["extensions"]
    require(isinstance(extensions, dict))
    for name in extensions:
        token(name)
    required = packet["requires"]
    require(isinstance(required, list))
    for name in required:
        token(name)
        require(name in extensions)
    require(len(required) == len(set(required)))

    if "precision" in required:
        # Measurement metadata leaves all observed timestamps in Unix seconds.
        require(extensions["precision"] in ("seconds", "millis"))
    if state["scheme"] not in SCHEMES or any(name != "precision" for name in required):
        return "unsupported"
    return "ok"


def classify(raw):
    try:
        require(len(raw) <= MAX_BYTES)
        packet = json.loads(
            raw.decode("utf-8"),
            object_pairs_hook=unique_object,
            parse_int=integer,
            parse_float=reject_number,
            parse_constant=reject_number,
        )
        check_encoding(packet)
        return check_packet(packet)
    except (ValueError, RecursionError):
        return "invalid"


def main():
    if sys.argv[1:] not in ([], ["relay"]):
        return 2
    raw = sys.stdin.buffer.read(MAX_BYTES + 1)
    status = classify(raw)
    if sys.argv[1:]:
        if status != "ok":
            return 1
        sys.stdout.buffer.write(raw)
    else:
        sys.stdout.buffer.write(status.encode("ascii") + b"\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
