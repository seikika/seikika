---
id: D01MA2HE135BKQ76GT8Q2Q7FKBG
decided: 2026-12-17T17:40:07Z
---

# Support portable observations for offline reports

## Decision Outcome

**From CLI 0.13.0, Seikika maintainers support `seikika.observations/1` and
`seikika.plan/1` for local and CI reports under one operator.** The
[private pilot](D01M9ZWZK2XX72EYER1X4DBZCXS.md) could change both ends
together. A public [file contract](../../experiments/evidence-contract/compatibility/profile.md)
lets independent producers supply measurements while each report applies
current policy. Ordinary reports still collect live data.

The operator authenticates jobs, checks their meaning and completeness,
and supplies the plan and expected source state independently of the packet.
Keep current grants, revocations and identity history outside restored data.
The CLI checks one invocation. A [bad pin](../../crates/seikika-cli/tests/observations.rs)
stops the report even with live fallback enabled. Packets grant no execution,
hosted admission, inventory mutation or action verification authority.

## Confirmation

The [launch trials](../research-log/2026-12-17-portable-observation-launch.md)
matched live and reused results and exercised SQL recovery. The older parent
read an ordinary report. The [upgrade tests](../../experiments/evidence-contract/compatibility.test.mjs)
use a frozen reader and a simulated successor in one repository. Neither
trial establishes interoperability across independent operators.

## Consequences

Keep both v1 formats readable throughout the supporting CLI major line,
including 0.x. Preserve meanings and defaults. Reject unsupported requirements
and retain original bytes through rollback. Announce retirement at least two
minor releases ahead and verify offline migration and rollback before removal.

## More Information

Reopen on unexplained differences from live results, lost provenance,
failed recovery or a wider trust boundary. Withdraw affected pins and rerun
the live gate. [Hosted admission](../design/evidence-contract.md#before-opening-hosted-admission)
requires a separate decision.
