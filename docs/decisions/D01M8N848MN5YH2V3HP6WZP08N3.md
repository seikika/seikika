---
id: D01M8N848MN5YH2V3HP6WZP08N3
decided: 2026-11-30T03:31:41Z
---

# Merge the rolling Version Packages PR to release

## Decision Outcome

A maintainer's merge of the same-repository Version Packages PR into main authorizes
publication of the versions changed by that PR. Verify the exact merge commit and
its main CI result before publishing. A portable version requires fresh assessments,
the image rehearsal and the crates.io registry smoke before tagging that commit.
The existing cargo-dist workflow builds the binary release and the release image.

Keep the npm and crates.io workflow identities, protected environments, pack checks,
provenance and retry paths established by D01M8BBPE4KN9NF9E9K3F9ZEE4Q and
D01M8BEC7ZX7TFBTSC47W1XQVV4. This replaces their separate manual dispatch as the
normal release decision. The publication lanes run independently. An npm-only
release leaves the portable version in place. See the [release guide](../RELEASING.md).
