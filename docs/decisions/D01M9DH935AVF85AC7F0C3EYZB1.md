---
id: D01M9DH935AVF85AC7F0C3EYZB1
decided: 2026-12-09T13:53:00Z
---

# Require opt-in for Port workflow triggers without version binding

## Decision Outcome

Block modern Port workflow submission by default. Port supports reading a specific workflow version. Its trigger starts the active workflow and offers no parameter to select that version. The active definition can change between preview and execution.

Allow a low-risk binding to opt in with `unversionedTrigger.expectedVersion`. Check the expected version during preview and again before reserving a submission. If the run response identifies another version, fail with the Port run ID and retain the receipt. The operator manages edits in Port during the submission window. Discovery and existing run reads remain available. [Port trigger API](https://docs.port.io/api-reference/trigger-a-workflow-run/) · [Compatibility design](../design/port-compatibility.md#delegation-and-delivery)
