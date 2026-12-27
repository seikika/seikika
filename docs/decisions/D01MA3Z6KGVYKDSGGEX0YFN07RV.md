---
id: D01MA3Z6KGVYKDSGGEX0YFN07RV
decided: 2026-12-18T07:08:00Z
---

# Exchange offline inputs through a digest-pinned manifest

## Decision Outcome

Seikika maintainers own the [dataset v1 profile](../design/portable-datasets.md).
An independent producer can write connector rows. An operator can package
existing [observation packets](D01MA2HE135BKQ76GT8Q2Q7FKBG.md) unchanged or
export a complete portal tree. All three routes use the same file reader.
The operator approves the root digest, state and freshness limit. Only the
operator can authorize the sources, review grants and child projections.

## Pros and Cons of the Options

Publishing the [private checkpoint](D01MA3NWJJEG1SGCNRK8FSGHAX5.md) would
couple other producers to the CLI build. Letting a measurement replace a
portal inventory would expand its authority. Digest-based filenames let
readers verify original bytes and keep commands and paths under local control.

## More Information

The [cross-reader cases](../../examples/portable-datasets/demo.py) and
[tree checks](../../crates/seikika-cli/tests/dataset_tree.rs) cover retained
bytes, additive metadata and unsupported requirements. Reopen on a mismatch
between implementations, a new binding algorithm or a request to delegate
authority, write inventory or combine independent issuers.
