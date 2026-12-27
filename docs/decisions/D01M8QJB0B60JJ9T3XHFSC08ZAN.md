---
id: D01M8QJB0B60JJ9T3XHFSC08ZAN
decided: 2026-12-01T01:07:00Z
---

# Plan cross-ecosystem release work by artifact identity

## Decision Outcome

Extend the Changesets SDK planner with directed rules for built outputs,
version floors, compatibility checks and publication prerequisites. Keep native
npm and Cargo dependency resolution and existing portable release units. Show
the complete plan on the human-reviewed Version Packages candidate. Keep the
publisher allowlists, protected environments and source approval independent
of graph discovery. See the [release contract](../RELEASING.md#cross-ecosystem-release-graph).
