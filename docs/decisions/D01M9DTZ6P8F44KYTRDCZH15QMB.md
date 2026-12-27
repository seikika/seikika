---
id: D01M9DTZ6P8F44KYTRDCZH15QMB
decided: 2026-12-09T16:42:44Z
---

# Confirm permission before using or integrating third-party tools

## Decision Outcome

Confirm that Seikika's intended use complies with the applicable terms of service, licenses, contracts, and other agreements before adopting a tool or proceeding with an integration. This applies to dependencies, hosted services, APIs, SDKs, and datasets across development, testing, CI, demos, distribution, and production. Free tiers, trials, and disposable accounts are in scope.

Reject any use that would violate an applicable term, license, or agreement. If permission is unclear, pause the affected activity and have the responsible maintainer resolve it with counsel or obtain written permission from the party entitled to grant it. Proceed only once the intended use is covered. Treat permission to access a service, use its API, redistribute its code, and publish results or artifacts as separate questions when they arise.

The maintainer proposing the use records the intended scope, applicable terms and versions, material restrictions, and the conclusion in the PR, design, or linked review record. Keep confidential agreements and evidence in the appropriate private record. Confirm again before a material change in terms or use, and pause affected existing use if new evidence raises an unresolved concern. See the [tool review procedure](../design/seikika-and-tools.md#review-third-party-permissions).
