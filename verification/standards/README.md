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

From the repository root, run `make -C verification check meta`. Rust and
Python both exercise [the examples](vectors.json). Each clause needs a pass,
an unknown and a failure for each requirement in isolation. The
[portal integration](../../integrations/portal/test.py) signs the observations
and checks the campaign. This proves coverage of the definitions. To claim
a crate meets a complexity limit we still need evidence from its own source.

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
