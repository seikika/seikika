---
id: D01M9DGJPYNWR30Y1QF8YVYCYK3
decided: 2026-12-09T13:41:09Z
---

# Ratchet individual findings with explicit keys

## Decision Outcome

A rule can set `findingIdentity: true` to compare stable evidence keys and their
occurrence counts. Its failing evidence is a list of stable strings or objects
with a string key and display text. A rule author can keep source locations in
the display text while the key stays stable when the finding moves.

An added occurrence blocks the gate, including when another key disappears in
the same change. The baseline records hashes per rule and entity. Existing
count baselines still compare the counts during migration. Strict CI requires
the keys to be recorded before it can accept the new policy with existing debt.

This resolves R1 in the [ratchet design](../design/ratchets.md#7-open-items).
The CLI tests cover migration from an existing count baseline, movement within a
file, replacement at the same count and duplicate occurrences.
