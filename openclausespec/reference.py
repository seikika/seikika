"""OpenClauseSpec draft reference. Only the YAML syntax reader needs PyYAML."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import yaml

ROOT = Path(__file__).resolve().parent
FIELDS = {"id", "must", "why", "fix", "evidence", "require"}
UUID = re.compile(r"urn:uuid:[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}")
LABEL = r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?"
HTTPS = re.compile(rf"https://{LABEL}(?:\.{LABEL})*(?:/[a-zA-Z0-9._~-]+)+")
UINT = re.compile(r"0|[1-9][0-9]*")
# YAML 1.2 Core non-string forms, after handling true, false and uint.
OTHER_CORE = re.compile(
    r"~|null|Null|NULL|True|TRUE|False|FALSE|0o[0-7]+|0x[0-9a-fA-F]+"
    r"|[-+]?(?:\.[0-9]+|[0-9]+(?:\.[0-9]*)?)(?:[eE][-+]?[0-9]+)?"
    r"|[-+]?\.(?:inf|Inf|INF)|\.(?:nan|NaN|NAN)"
)


def uint(text):
    if len(text) > 20 or not UINT.fullmatch(text) or int(text) >= 2**64:
        raise ValueError("expected an unsigned 64-bit decimal integer")
    return int(text)


def nonblank(value):
    return isinstance(value, str) and bool(value.strip(" \t\r\n"))


def identifier(text):
    return UUID.fullmatch(text) or (HTTPS.fullmatch(text)
                                    and not {".", ".."}.intersection(text.split("/")))


def yaml_value(node):
    # Resolve from syntax nodes. A conventional load would erase duplicate keys
    # and silently turn strings such as 'on' into YAML 1.1 booleans.
    if isinstance(node, yaml.MappingNode):
        result = {}
        for key, value in node.value:
            name = yaml_value(key)
            if not nonblank(name) or name == "<<" or name in result:
                raise ValueError(f"invalid or duplicate key {name!r}")
            result[name] = yaml_value(value)
        return result
    if not isinstance(node, yaml.ScalarNode):
        raise ValueError("expected a mapping or scalar")
    text = node.value
    text.encode("utf-8")  # Reject surrogate escapes.
    if node.style:
        return text
    if text in ("true", "false"):
        return text == "true"
    if UINT.fullmatch(text):
        return uint(text)
    if not text or OTHER_CORE.fullmatch(text):
        raise ValueError(f"unsupported plain scalar {text!r}")
    return text


class CoreLoader(yaml.BaseLoader):
    """Use YAML 1.2 non-break characters, plain keys and inline whitespace."""

    def __init__(self, text):
        super().__init__(text)
        # PyYAML 6.x uses its reader buffer for line counting and lookahead.
        # Give those operations ordinary characters at the same positions.
        # Copy actual tokens from the original, preserving spelling and escapes.
        self.original = self.buffer
        if any(ch in text for ch in "\x85\u2028\u2029"):
            self.buffer = self.original.translate(str.maketrans("\x85\u2028\u2029", "···"))

        # Keep compiled, equal-length views. A tab separates tokens only
        # after indentation. Quoted escapes and copied text keep their tabs.
        self.quoted = self.buffer
        if "\t" in text:
            self.buffer = re.sub(r"[^ \t\r\n][^\r\n]*", lambda m: m[0].replace("\t", " "), self.buffer)
        self.plain = self.buffer.replace("?", "·")

    def check_key(self):
        # YAML 1.2 §7.3.3. "?name" is a plain key, including in flow mappings.
        return self.peek(1) in ("\0 \t\r\n,[]{}" if self.flow_level else "\0 \t\r\n")

    def check_plain(self):
        return (self.peek() == "?" and not self.check_key()) or super().check_plain()

    def scan_plain(self):
        normal, self.buffer = self.buffer, self.plain
        try:
            return super().scan_plain()
        finally:
            self.buffer = normal

    def scan_flow_scalar(self, style):
        normal, self.buffer = self.buffer, self.quoted
        try:
            return super().scan_flow_scalar(style)
        finally:
            self.buffer = normal

    def prefix(self, length=1):
        return self.original[self.pointer:self.pointer + length]


def load_clause(raw):
    """Validate one clause from its original bytes, raising ValueError on error."""
    text = raw.decode("utf-8")
    forbidden = (yaml.tokens.DirectiveToken, yaml.tokens.AnchorToken,
                 yaml.tokens.AliasToken, yaml.tokens.TagToken)
    try:
        if text.startswith("\ufeff") or any(isinstance(t, forbidden) for t in yaml.scan(text, Loader=CoreLoader)):
            raise ValueError("BOM, directive, anchor, alias or tag")
        clause = yaml_value(yaml.compose(text, Loader=CoreLoader))
    except (yaml.YAMLError, RecursionError, OverflowError) as error:
        raise ValueError("invalid YAML") from error
    if not isinstance(clause, dict) or clause.keys() != FIELDS:
        raise ValueError("expected the six clause fields")
    for name in FIELDS - {"require"}:
        if not nonblank(clause[name]):
            raise ValueError(f"expected nonblank text in {name}")
    if not identifier(clause["id"]) or not identifier(clause["evidence"]):
        raise ValueError("invalid identifier")
    require = clause["require"]
    if not isinstance(require, dict) or not require:
        raise ValueError("expected a nonempty requirement mapping")
    for name, rule in require.items():
        if type(rule) in (bool, int):
            continue
        if not (isinstance(rule, dict) and rule.keys() in ({"min"}, {"max"})
                and type(next(iter(rule.values()))) is int):
            raise ValueError(f"invalid test for {name!r}")
    return clause


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        key.encode("utf-8")
        if not nonblank(key) or key in result:
            raise ValueError(f"invalid or duplicate JSON key {key!r}")
        result[key] = value
    return result


def invalid_number(text):
    raise ValueError(f"invalid JSON number {text!r}")


def read_json(raw):
    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique_object,
                      parse_int=uint, parse_float=invalid_number, parse_constant=invalid_number)


def valid_facts(facts):
    return isinstance(facts, dict) and all(type(v) in (bool, int) for v in facts.values())


def evaluate(clause, facts, *, subject_matches=True, evidence=None):
    """Conformance interface. Pass YAML and JSON bytes, or None for absent facts."""
    return assess(clause, facts, subject_matches=subject_matches, evidence=evidence)["status"]


def assess(clause, facts, *, subject_matches=True, evidence=None):
    """Return a decision and the machine-readable basis, in verifier check order."""
    try:
        document = load_clause(clause)
    except ValueError:
        return dict(status="invalid-clause", basis="invalid_clause")
    if facts is None:
        return dict(status="unknown", basis="unavailable")
    try:
        values = read_json(facts)
    except (ValueError, RecursionError):
        values = None
    if not valid_facts(values):
        return dict(status="unknown", basis="invalid_statement")
    if subject_matches is not True:
        return dict(status="unknown", basis="subject_mismatch")
    if evidence not in (None, document["evidence"]):
        return dict(status="unknown", basis="contract_mismatch")
    status = decide(document["require"], values)
    return dict(status=status, basis="missing_facts" if status == "unknown" else "evaluated")


def expectation(case):
    status = case["expected"]
    default = {"invalid-clause": "invalid_clause", "unknown": "missing_facts"}.get(status, "evaluated")
    return dict(status=status, basis=case.get("expected_basis", default))


def decide(require, facts):
    """Compare already validated tests and facts with trusted, matching bindings."""
    status = "pass"
    for name, rule in require.items():
        actual = facts.get(name)
        if isinstance(rule, dict):
            op, threshold = next(iter(rule.items()))
            expected = int
        else:
            op, threshold = "equal", rule
            expected = type(rule)
        if type(actual) is not expected:
            status = "unknown"
        elif not {"equal": actual == threshold,
                  "min": actual >= threshold,
                  "max": actual <= threshold}[op]:
            return "fail"
    return status


def measure(require, cases):
    """Observe existing example decisions. No policy thresholds live here."""
    uncovered = set(require)
    counts = {"passes": 0, "unknowns": 0, "disagreements": 0}
    for facts, expected in cases:
        actual = decide(require, facts)
        if actual != expected:
            counts["disagreements"] += 1
        elif actual == "pass":
            counts["passes"] += 1
        elif actual == "unknown":
            counts["unknowns"] += 1
        else:
            # A failure isolates a requirement only when all other comparisons pass.
            outcomes = {name: decide({name: rule}, facts) for name, rule in require.items()}
            failures = [name for name, status in outcomes.items() if status == "fail"]
            if len(failures) == 1 and "unknown" not in outcomes.values():
                uncovered.discard(failures[0])
    return dict(counts, untested=len(uncovered)), sorted(uncovered)


def examples(path, vectors):
    require = load_clause(path.read_bytes())["require"]
    return measure(require, ((facts, expected) for name, facts, expected in vectors
                             if name == path.stem))


def check_conformance():
    cases = read_json((ROOT / "conformance.json").read_bytes())
    names = set()
    failures = []
    required = {"name", "clause", "facts", "expected"}
    for case in cases:
        if not required <= case.keys() <= required | {"subject_matches", "evidence", "expected_basis"}:
            raise ValueError(f"unexpected case fields {case.keys()}")
        name = case["name"]
        if not nonblank(name) or name in names:
            raise ValueError(f"invalid or duplicate case name {name!r}")
        names.add(name)
        facts = case["facts"]
        if (not isinstance(case["clause"], str)
                or not isinstance(facts, (str, type(None)))
                or not isinstance(case.get("subject_matches", True), bool)
                or not isinstance(case.get("evidence", ""), str)):
            raise ValueError(f"invalid inputs for case {name}")
        actual = assess(case["clause"].encode(), None if facts is None else facts.encode(),
                          subject_matches=case.get("subject_matches", True),
                          evidence=case.get("evidence"))
        if actual != expectation(case):
            failures.append(f"{name} expected {expectation(case)}, observed {actual}")
    if failures or not cases:
        raise SystemExit("Conformance failed\n" + "\n".join(failures))
    print(f"Passed {len(cases)} conformance cases")


def main():
    vectors = read_json((ROOT / "vectors.json").read_bytes())
    for name, facts, expected in vectors:
        if not valid_facts(facts) or expected not in ("pass", "fail", "unknown"):
            raise ValueError(f"invalid behavior example for {name}")
    if len(sys.argv) == 2:
        facts, _ = examples(Path(sys.argv[1]), vectors)
        print(json.dumps({"predicateType": "https://example.org/evidence/clause-examples/v1",
                          "predicate": facts}))
        return
    if len(sys.argv) != 1:
        raise SystemExit("usage: reference.py [example.yaml]")
    examples_dir = ROOT / "examples"
    expected = {"backups", "behavior", "selection", "suite", "tests"}
    files = sorted(p for p in examples_dir.rglob("*") if p.suffix in {".yaml", ".yml"})
    if set(files) != {examples_dir / f"{name}.yaml" for name in expected}:
        raise SystemExit("Review the inventory of governed clauses before adding or retiring one.")
    if {v[0] for v in vectors} != expected:
        raise SystemExit("Examples must cover the entire governed inventory.")
    policy_bytes = (examples_dir / "behavior.yaml").read_bytes()
    if sha256(policy_bytes).hexdigest() != (ROOT / "behavior.sha256").read_text().strip():
        raise SystemExit("Review the proposed policy against the prior edition before changing the pin.")
    policy = load_clause(policy_bytes)["require"]
    failures = []
    for path in files:
        facts, untested = examples(path, vectors)
        status = decide(policy, facts)
        print(path.name, status, facts)
        if status != "pass":
            failures.append((path.name, untested))
    if failures:
        raise SystemExit(f"Clause behavior failed (file, untested requirements): {failures}")
    print(f"Passed {len(vectors)} decisions across {len(files)} clauses")
    check_conformance()


if __name__ == "__main__":
    main()
