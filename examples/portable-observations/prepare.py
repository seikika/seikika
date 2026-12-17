"""Run only in the trusted controller with authenticated job output and metadata."""

import argparse
import json
import re
from hashlib import sha256
from pathlib import Path

# Controller policy for the one-file example, independent of both exports.
SUBJECT = "file:app.py"
LINES = {1, 2, 4}
URI = "file:///build/app.py"


def missed(raw, status):
    rows = raw.decode().splitlines()
    if status != 0 or rows[0] != "SF:app.py" or rows[-1] != "end_of_record":
        raise ValueError("expected successful coverage for app.py")
    hits = {}
    totals = []
    for row in rows[1:-1]:
        if match := re.fullmatch(r"DA:([0-9]+),([0-9]+)", row):
            line, count = map(int, match.groups())
            if line in hits:
                raise ValueError("duplicate line")
            hits[line] = count > 0
        elif row.startswith(("LF:", "LH:")):
            totals.append(row)
        elif not row.startswith(("FN:", "FNDA:", "FNF:", "FNH:")):
            raise ValueError("unexpected LCOV field")
    if hits.keys() != LINES or totals != [
        f"LF:{len(LINES)}",
        f"LH:{sum(hits.values())}",
    ]:
        raise ValueError("incomplete or inconsistent line inventory")
    return len(LINES) - sum(hits.values())


def unique(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate SARIF key")
    return dict(pairs)


def findings(raw, status, target):
    doc = json.loads(raw, object_pairs_hook=unique)
    [run] = doc["runs"]
    driver = run["tool"]["driver"]
    if (doc["version"], driver["name"], driver["version"], target) != (
        "2.1.0",
        "ruff",
        "0.14.0",
        "app.py",
    ):
        raise ValueError("unexpected Ruff run")
    results = run["results"]
    if (
        not isinstance(results, list)
        or status != int(bool(results))
        or "invocations" in run
    ):
        raise ValueError("Ruff did not complete as expected")
    for result in results:
        [location] = result["locations"]
        if location["physicalLocation"]["artifactLocation"]["uri"] != URI:
            raise ValueError("unexpected Ruff subject")
    return len(results)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(raw):
    return sha256(raw).hexdigest()


def prepare(args):
    state = dict(scheme="tree", value=args.revision)
    context = dict(scope="team", portal="app", state=state)
    lcov = (args.inputs / "coverage.lcov.txt").read_bytes()
    sarif = (args.inputs / "ruff.sarif").read_bytes()
    lines = missed(lcov, args.coverage_exit)
    diagnostics = findings(sarif, args.ruff_exit, args.ruff_target)
    args.output.mkdir(mode=0o700)

    def source(connector, kind, field, value, artifact, observed, procedure):
        identity = dict(
            connector=connector,
            issuer="ci",
            procedure=procedure,
            task=digest(encode([procedure, SUBJECT, sorted(LINES), URI])),
        )
        attempt = f"{connector}.{args.attempt}"
        row = dict(
            kind=kind, externalId=SUBJECT, observed=observed, data={field: value}
        )
        packet = encode(
            dict(
                format="seikika.observations/1",
                **context,
                **identity,
                requires=[],
                extensions={},
                attempt=attempt,
                id=attempt,
                observed=observed,
                artifact=digest(artifact),
                records=[row],
            )
        )
        pin = digest(packet)
        (args.output / f"{pin}.json").write_bytes(packet)
        return dict(
            **identity,
            maxAgeSeconds=3600,
            timestamped=True,
            sha256=pin,
            expected={kind: [SUBJECT]},
            fields={field: "integer"},
        )

    sources = [
        source(
            "coverage",
            "lines",
            "missed",
            lines,
            lcov,
            args.coverage_time,
            "coverage.py.7.18.0.lines.v1",
        ),
        source(
            "lint",
            "diagnostics",
            "findings",
            diagnostics,
            sarif,
            args.ruff_time,
            "ruff.0.14.0.isolated.v1",
        ),
    ]
    plan = encode(dict(format="seikika.plan/1", **context, sources=sources))
    (args.output / "plan.json").write_bytes(plan)
    return digest(plan)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    for key in ("revision", "attempt", "ruff-target"):
        parser.add_argument("--" + key, required=True)
    for tool in ("coverage", "ruff"):
        parser.add_argument(f"--{tool}-time", type=int, required=True)
        parser.add_argument(f"--{tool}-exit", type=int, required=True)
    print(prepare(parser.parse_args()))
