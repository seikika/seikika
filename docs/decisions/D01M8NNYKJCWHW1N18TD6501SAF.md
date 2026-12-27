---
id: D01M8NNYKJCWHW1N18TD6501SAF
decided: 2026-11-30T07:33:00Z
---

# Use the published Changesets SDK for candidate generation

## Decision Outcome

Use the Changesets reader, release-plan assembler and applicator on staged manifests.
Delegate npm semver, dependent propagation, package edits and release notes to those
modules. Project the portable group into the SDK graph, then update Cargo pins and
package YAML from its result. Check the lockfile and install all edits together.

Run TypeScript directly on Node 24 with pnpm's frozen lockfile. This reuses the runtime
used to build and verify the shipped npm packages. Bun can execute the same planner.
The release PR merge and protected publisher workflows follow D01M8N848MN5YH2V3HP6WZP08N3.
