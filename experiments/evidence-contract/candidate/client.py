"""Line-oriented reader and writer for the immutable observation candidate."""

import json
import re
import sys

RECORD = (
    "version",
    "source",
    "id",
    "subject",
    "revision",
    "observed",
    "task",
    "native",
    "procedure",
    "kind",
    "facts",
)
FACTS = {
    (1, "coverage"): ("hit", "total"),
    (2, "coverage"): ("hit", "total", "files", "unit"),
    (1, "findings"): ("count",),
    (2, "findings"): ("count", "scanned", "complete"),
}
TOKEN = re.compile(r"[A-Za-z0-9._:-]{1,128}")
COMMIT = re.compile(r"[a-f0-9]{40}")
DIGEST = re.compile(r"[a-f0-9]{64}")


def require(condition):
    if not condition:
        raise ValueError("invalid")


def unique_object(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def decimal(token):
    require(token != "-0")
    return int(token)


def parse(text):
    return json.loads(text, object_pairs_hook=unique_object, parse_int=decimal)


def compact(obj):
    return json.dumps(obj, separators=(",", ":"))


def ordered(obj, fields):
    require(isinstance(obj, dict) and obj.keys() == set(fields))
    return {key: obj[key] for key in fields}


def integer(value, low=0, high=1_000_000_000):
    # bool is an int subclass in Python.
    require(type(value) is int and low <= value <= high)
    return value


def validate_facts(value, version, kind):
    facts = ordered(value, FACTS[version, kind])
    if kind == "coverage":
        total = integer(facts["total"], 1)
        integer(facts["hit"], 0, total)
        if version == 2:
            integer(facts["files"], 1, total)
            require(facts["unit"] == "line")
    else:
        integer(facts["count"])
        if version == 2:
            integer(facts["scanned"], 1)
            require(isinstance(facts["complete"], bool))
    return facts


def validate(value, ceiling):
    record = ordered(value, RECORD)
    version = integer(record["version"], 1, ceiling)
    for key in ("source", "id", "subject"):
        require(isinstance(record[key], str) and TOKEN.fullmatch(record[key]))
    revision = record["revision"]
    require(isinstance(revision, str) and COMMIT.fullmatch(revision))
    integer(record["observed"], 1, 4_102_444_800)
    for key in ("task", "native", "procedure"):
        require(isinstance(record[key], str) and DIGEST.fullmatch(record[key]))
    kind = record["kind"]
    require(kind in ("coverage", "findings"))
    record["facts"] = validate_facts(record["facts"], version, kind)
    return record


def exchange(request):
    require(isinstance(request, dict))
    ceiling = integer(request.get("max"), 1, 2)
    if request.get("op") == "write":
        require(request.keys() == {"op", "max", "value"})
        return {"packet": compact(validate(request["value"], ceiling))}

    require(request.get("op") == "read" and request.keys() == {"op", "max", "packet"})
    packet = request["packet"]
    require(isinstance(packet, str) and 1 <= len(packet) <= 2048 and packet.isascii())
    record = validate(parse(packet), ceiling)
    # Comparing the original bytes catches alternate spellings, spacing and order.
    require(packet == compact(record))
    return {"value": record}


def main():
    for line in sys.stdin.buffer:
        try:
            response = exchange(parse(line.decode("utf-8")))
        except (ValueError, RecursionError):
            response = {"error": "invalid"}
        print(compact(response), flush=True)


if __name__ == "__main__":
    main()
