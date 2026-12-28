---
id: D01M9BJCEK6DV4DZ4KMDJEB8CHT
decided: 2026-12-08T19:34:12Z
---

# Federate Port through its catalog and self-service APIs

## Decision Outcome

Use one connector entry per Port installation and the existing action preview and run lifecycle.
Ship the Port read surface outside core. A generic, opt-in machine-token exchange scopes Port
clients to one surface mount and one catalog user. Model independent assessments as entities when
an operator publishes them into Port. See [Port compatibility](../design/port-compatibility.md).

An action submission with an uncertain outcome remains reserved until an operator inspects Port.
The submission endpoints lack a documented idempotency key. The journal is the durability
contract for at-most-once submission across retries and worker restarts.
