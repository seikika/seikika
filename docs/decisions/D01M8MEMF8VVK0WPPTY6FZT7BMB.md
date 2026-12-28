# Review staged changes locally before committing

## Decision Outcome

Maintainers use Open Code Review on the staged first-parent diff. They resolve findings and record the two Git tree IDs in the commit trailer. The `local-code-review` package scores the maintainer's attestation against the resulting commit. The Seikika checkout has a dedicated portal at `.seikika/commit-review`.

## Context and Problem Statement

The federation review after PRs #216 and #217 found discrepancies between the published tree, source filters and live search. A review before commit gives the author an opportunity to catch these cases while changing the code. Detached candidates preserve partial staging. The score measures attested review coverage and leaves the decision about a finding with the maintainer.

## More Information

[Maintainer SDLC](../design/maintainer-sdlc.md) · [Package workflow](../../packages/local-code-review/README.md)
