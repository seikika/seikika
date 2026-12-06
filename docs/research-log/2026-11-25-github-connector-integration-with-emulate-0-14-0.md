---
date: 2026-11-25
pr: 109
commit: a1e568deb4
---

# GitHub connector integration with Emulate 0.14.0

Four cases passed after a clean lockfile install. The built connector returned scoped repository facts and a missing ID, followed CODEOWNERS precedence after file deletions, exchanged a signed App JWT and respected its selected repository, and surfaced a 401 as a failed refresh. Coverage and remaining API gaps are listed in the [maintainer SDLC](../design/maintainer-sdlc.md#github-connector-test-proposal).
