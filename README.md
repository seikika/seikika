# OpenClauseSpec · 0.3.0-draft.1

This unpublished draft defines one clause and how to decide whether a supplied observation satisfies it. [FORMAT.md](FORMAT.md) is normative. Select the profile out of band and check the [compatibility notes](FORMAT.md#compatibility-and-versioning) before changing profiles.

Our [foundational charter](CHARTER.md) requires us to check our own clauses, including the rule that governs them. Run `make check` with Python and PyYAML.

A clause is one reviewable requirement with a stable ID and a decision anyone can reproduce from the same facts. Start with a single UTF-8 YAML file in the repository that needs it.

```yaml
id: urn:uuid:bd46b5d2-56ac-44e5-a82f-c3c5ea3fb001
must: The selected unit suite must pass at least one test and have no failures or skips.
why: A green exit can hide an empty or disabled suite.
fix: Restore test discovery, enable skipped tests and fix failing cases.
evidence: https://example.org/evidence/test-counts/v1
require:
  passed: {min: 1}
  failed: 0
  skipped: 0
```

The team that owns the suite chooses how to run it. A team adopting the clause can keep its own runner. Both agree on what the counts mean. A receipt containing one pass and no failures or skips satisfies this clause. A zero exit code by itself leaves the result unknown.

Read the [format and example measurement contracts](FORMAT.md) and compare [unit tests](examples/tests.yaml) with a [restore drill](examples/backups.yaml). The project that maintains a clause owns its wording. Each adopter decides scope, exemptions, source of evidence and enforcement.

## Two questions about one run

The same observation can answer [did any selected test fail unexpectedly?](examples/suite.yaml) and [did we deselect any collected cases?](examples/selection.yaml). A report that omits deselections can settle the first question and leave the second unknown. Changing a threshold changes the clause edition. Changing how a skip is counted changes the measurement contract.

## Can a clause check itself?

[Our behavior clause](examples/behavior.yaml) requires a passing example, an unknown example, one isolated failure per requirement and zero disagreements. Its own six examples exercise those same four requirements. The reference implementation first runs those finite examples and counts outcomes. It then compares those counts with the rule once. There is no recursive call to evaluate the evaluator.

Run `python3 reference.py` to check all examples or `python3 reference.py examples/behavior.yaml` to emit just the [measurement](FORMAT.md#checking-a-clause-with-a-clause) for this clause. This is a consistency check. A consumer should review changes against its last accepted edition, especially if the rule and examples change together.

## Try the decision rules

```sh
python3 -m pip install -r requirements.txt
make check
```

[The reference evaluator](reference.py) checks the [governed examples](vectors.json) and [validation and decision cases](conformance.json). The latter preserve YAML and JSON as raw text so independent implementations can detect duplicate keys and exact numeric spellings. See the [corpus interface](FORMAT.md#conformance-cases). `make check` also exercises malformed bytes and the measurement of isolated failures.

From this directory, try the same observation against two clauses.

```python
from pathlib import Path
from reference import evaluate

facts = b'{"passed":3,"failed":0}'
for name in ("suite", "selection"):
    raw = Path(f"examples/{name}.yaml").read_bytes()
    print(name, evaluate(raw, facts, subject_matches=True,
                         evidence="https://example.org/evidence/test-counts/v2"))
# suite pass
# selection unknown
```

`evaluate` takes clause and facts bytes, or `None` for absent facts. Its defaults assume matching subject and evidence for fixtures. `load_clause` validates clause bytes and raises `ValueError` on invalid input. `decide` expects validated mappings and a usable observation. The reference uses PyYAML for syntax with explicit Core scalar resolution. Its coverage is limited to the tested cases. It does not authenticate evidence, establish subject bindings, run external commands or guarantee safe resource use on hostile inputs.

This experimental revision replaces the earlier package and engine design. No runtime, registry, signing system, organization hierarchy or command syntax is required to exchange these files.

## Independent implementation

A separate implementer received only FORMAT.md and a YAML library. Before seeing the shared corpus, the [JavaScript implementation](independent/README.md) produced all 109 expected outcomes on its first blind run. It has its own parser, exact integer handling and tests. The comparison driver withholds expected outcomes from the implementation.

With Node.js 20 or newer, run `npm ci --prefix independent --ignore-scripts` and `make independent` to compare the two implementations on the raw corpus, the five example clauses and 54 generated boundary cases. These finite tests do not certify arbitrary YAML parsers, the truth of observations or a production trust policy.
