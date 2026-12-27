---
id: D01MAV4TT4P8YSHQ2VRVW8CTHET
decided: 2026-12-27
---

# Adopt MADR headings and preserve the original decision text

## Context and Problem Statement

Seikika maintainers need to find the decision in records ranging from a single
table row to a comparison of several prototypes. The [editing rule](D01M97554M5GE1XD815V74FAA40.md)
allows only link repairs. This decision grants one exception for the 310 files
at Git revision `b19c0fc4e0dc54a125d52a77c1d4cc361e19eb03`.

## Considered Options

Applying the outline only to new records would leave readers searching for older
outcomes. Rewriting old prose would make later interpretations hard to distinguish
from the reasons available to the original author.

## Decision Outcome

Use the [MADR outline](README.md#write-a-record) with our existing filenames and
metadata. Insert headings and spacing once. Preserve every original line in order.
The link repair rule continues to govern later edits. Maintainers record a changed
choice in a new file and cite the earlier one.

## Consequences

Readers can find each outcome under the same heading. Some decisions combine the
choice and its reasons in a single sentence. Leave those together. A missing
section carries no conclusion about what the author considered.

## Confirmation

Compare each historical file with the [baseline](https://github.com/seikika/seikika/tree/b19c0fc4e0dc54a125d52a77c1d4cc361e19eb03/docs/decisions)
using the [migration check](../design/decision-files.md#verify-the-migration).
Reopen if a heading changes the apparent meaning or a reader cannot recover
the original. The [decision standard](../../verification/standards/decision-guard.yaml)
continues to require evidence for live obligations.
