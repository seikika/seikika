---
date: 2026-11-29
pr: 216
commit: b32fa08167
---

# Nested component portals in a checkout and on GitLab

On Linux, tested the maintainer and operator SDLC on the Seikika checkout at
`ed7e2c16` with the component implementation applied. A live workspace scan in the
[monorepo fixture](../../examples/nested-monorepo/README.md) measured both three-line
source files. The Rust and TypeScript leaf policies returned opposite results.
The Rust leaf's own meta-rule check reached gold and verified both outcomes on
its fixture suite. Chromium opened both source-qualified size scorecards.
A generated 150-edge chain carried a deepest-leaf catalog alias through export
and a second portal's artifact import. An earlier run exposed the JSON decoder's
nesting limit. The shallow publication table is covered by this round trip.

Ran the self portal with `--tree --skip runner,github-actions` and the
benchmark-authoring portal independently. Their 27 shared benchmark scores
matched. Both child runs produced the same three proposal scores, including
the failed grader challenge for `proposal:report-to-checkout`. The
[design and scope assessment](../design/component-portals.md) records why
this component belongs in the graph.

The disposable GitLab CE 19.6.1 integration seeded a private group, two
successive subgroups and a project in the deepest namespace. Both the Rust
and Python connectors passed 12 conformance checks, matched every record
and returned the same results on scoped refresh. The fixture also replays
a four-group chain without a GitLab instance.
