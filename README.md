# OpenClauseSpec · repo-first draft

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
python3 reference.py
```

[The reference evaluator](reference.py) runs the [shared vectors](vectors.json) on well-formed inputs. It illustrates decision semantics only. It assumes trusted, well-formed fixtures and does not authenticate evidence or run external commands. Each vector gives an example basename, predicate object and expected decision. Other consumers can replay them independently.

This experimental revision replaces the earlier package and engine design. No runtime, registry, signing system, organization hierarchy or command syntax is required to exchange these files.
