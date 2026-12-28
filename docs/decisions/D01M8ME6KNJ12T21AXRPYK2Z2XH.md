---
id: D01M8ME6KNJ12T21AXRPYK2Z2XH
decided: 2026-11-29T19:58:52Z
---

# Run live advisory monitoring and track current product security evidence

## Decision Outcome

The maintainer SDLC runs a weekly advisory workflow on `main`. It checks
maintained npm lockfiles and the shipped Cargo lockfile against live OSV and
checks action references with authenticated zizmor. The offline workflow
ratchet includes internal composite actions. The pinned RustSec scan remains
the reproducible Cargo gate because advisory publication independently changes
live results. Maintainers review the queues weekly and check the pin monthly.

Deployment defaults and connector isolation have a maintainer-owned product
security track and campaign. The campaign uses CI test contracts and current
reviews. The Backstage comparison keeps the evidence from its original run.

## More Information

**Status:** Implemented in the maintainer repository.

**Where:** [Security monitoring and product security](../design/security-operations.md).
