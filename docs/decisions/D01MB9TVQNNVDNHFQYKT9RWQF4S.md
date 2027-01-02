---
id: D01MB9TVQNNVDNHFQYKT9RWQF4S
decided: 2027-01-01T23:55:17Z
---

# Share the report client and let operators choose how to deliver Mermaid

## Context and Problem Statement

Portal maintainers ship the [document viewer](../design/documents.md) and offline reports
in one executable. The UI used 7,573,120 bytes at eb9fee750. Mermaid accounted for 3,604,564
of them. The offline report repeated most of the hosted Vue app. Some operators can serve
static files separately. Others need the entire portal to work on a disconnected network.

## Decision Outcome

Keep the self-contained default from [the diagram decision](D01MAR2919BYY8VPKJKET18229F.md).
Allow a [build-time choice](../../npm/ui/README.md) of a same-origin mirror or jsDelivr
for the Mermaid script alone. Compute its version and integrity hash from the locked package.
Only the public build adds the hash to the diagram frame's script policy. Keep the sandbox,
strict rendering and SVG image boundary. If verification fails, show the source.

Use one theme import in the report component. Store the stock report script and styles once
in the portal. The CLI inlines the same bytes in a standalone export. Keep a separate client
for custom extensions so the hosted app can load them on demand and the offline app can
include them all. Reject a shared script that requires a module loader.

## Consequences

The default build saves about 1.67 MB. External delivery saves another 3.60 MB and adds a
dependency on the chosen host for diagrams. It leaves the initial catalog transfer unchanged.

Codex reviewed the [jsDelivr terms](https://github.com/jsdelivr/jsdelivr/blob/master/Terms%20of%20Use.md)
of 5 October 2026, sections 1, 2 and 4–6. Serving the public npm library fits the permitted
use. It requires no account or subscription. Retain Mermaid's MIT notice. The operator must
approve the terms and visitor metadata disclosure before opting in. Recheck terms and
license on a provider or distribution change.

## Confirmation

The workspace build checks [byte limits](../../npm/ui/scripts/budget.mjs) and gzip round trips.
[Browser checks](../../npm/report-ui/scripts/portal-bundle.mjs) cover the offline export,
the pinned script, a changed file, denied access and an outage. Keep the hostile document
check for the default build. Revisit sharing if the bundler changes the module boundary
or the standalone export needs network access.
