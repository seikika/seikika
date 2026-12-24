# Internal clause inventory

We apply [the behavior standard](behavior.yaml) to each of these 86 definitions,
including itself. The approved [edition](behavior.sha256) makes a weaker
candidate detectable. The [inventory](inventory.tsv) records each contract
and its intended mode in the foundation trial. The [migration map](MIGRATION.md)
preserves that trial's decisions. The [maintainer portal](../../.seikika/README.md)
continues to enforce this repository's engineering policy.

Start with [function complexity](function-complexity.yaml) and
[the tighter target](simple-functions.yaml). Both read the same measured maximum.
A complexity of 18 meets the ceiling of 30 and misses the target of 15.

## What CI verifies

From the repository root, run `mise run verification:check ::: verification:meta`. Rust and
Python both exercise [the examples](vectors.json). Each clause needs a pass,
an unknown and a failure for each requirement in isolation. The
[portal integration](../../integrations/portal/test.py) signs the observations
and checks the campaign. This proves coverage of the definitions. To claim
a crate meets a complexity limit we still need evidence from its own source.

The meta task runs [clause analysis](../../openclausespec/README.md#review-a-change-before-adoption)
on this inventory. Within a contract we check whether one observation could meet
both targets. The scan also checks whether several clauses together imply another.
A contradiction fails the scan. Implications remain visible so we
can review the purpose of different targets. For example, the 80-line target
implies the 150-line ceiling. Keep both to distinguish progress from a violation
of the ceiling.

To compare two checkouts, run the following from a trusted checkout. Each
argument before the reference points to a directory containing `standards/`.

```sh
python3 -B verification/tools/amendment.py "$BASE/verification" "$PROPOSED/verification" openclausespec/reference.py
```

For edited clauses, compare `semantics` with `replay`. The former reasons about
all fact objects and the latter shows changed outcomes on worked examples.
The `amendments` artifact on pull requests compares the base inventory with the
proposed checkout. Look in `semantics.counterexamples` for synthetic changes
that the worked examples may miss. A changed contract requires new evidence.
Use a signed roster for claims about actual repositories. CI runs the proposed
code, so repeat the comparison from a trusted checkout before approving adoption.

## Independent evidence

Use the [measurement guide](MEASUREMENTS.md) for the review scope and
denominator. Choose the expected subjects, allowed signer, procedure and
challenge before accepting evidence. A missing review stays unknown.

## Add or share a standard

1. Write one YAML file. Give an incompatible measurement a new evidence ID.
2. Update the inventory and examples. Check the change against the previous
   approved policy. Record any change of scope and obtain independent review.
3. Share the file directly or [pack a set](../README.md#share-the-definition).
   Each consumer decides whether and where to enforce the clause.
