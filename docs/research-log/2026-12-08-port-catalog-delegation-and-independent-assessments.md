---
date: 2026-12-08
---

# Port catalog, delegation, and independent assessments

The Port connector and read surface ran against synthetic Port servers over HTTP. One served
Seikika portal loaded both accounts, kept their identical entity identifiers separate, and
verified a delegated run in each account. Both accounts saw one submission. Re-running the
publisher left five distinct assessment rows for the chosen account. The Port SaaS path awaits
an account. [Design](../design/port-compatibility.md)

## Primary evidence

| Source | Checked |
| --- | --- |
| [Port OpenAPI](https://docs.port.io/openapi.json), SHA-256 `3acc5f99137d26480c71bf2daad33d839cf4195531b650f59b974d9800e24ab8` | Regions, token envelope, blueprint-scoped search and continuation, legacy and workflow invocation, run lookup, Port blueprint and scorecard shapes. Six fixture definitions and requests validated with the public schemas. |
| [Port Ocean e1f4bef](https://github.com/port-labs/ocean/tree/e1f4bef9f341344d5d84292748a982b40c6bce5d/port_ocean/clients/port) | Client credentials, JWT expiry, entity searches and action progress. |
| [Port Terraform provider 4bcd1e6](https://github.com/port-labs/terraform-provider-port-labs/tree/4bcd1e62acc7b60cdd39713e0a721ee123870181/internal/cli) | Action definition and scorecard response wrappers. |
| [Port action run guide](https://docs.port.io/workflows/actions-and-automations/reflect-action-progress/) | Run statuses and the older action identifier shape. |

## Reproducible checks

- `seikika test examples/port-federation` and `seikika test packages/port/tests` each pass five assertions.
- `cargo test -p seikika-connector-port --test contract -- --include-ignored` passes seven tests, including the end-to-end run and 22 generic connector conformance checks. It exercises interrupted pagination, rate limiting, token renewal, cross-account action targeting, two-process submission races, and ambiguous run recovery.
- `cargo test -p seikika-surface-port -p seikika-surface -p seikika-surface-backstage` checks caller visibility, credential isolation, pagination, query behavior, and existing surface behavior.
- The API, model, and auth regression suites pass serially with OpenFGA. The parallel run encountered a transient OpenFGA startup 401.
- The public package verifier and connector-directory browser journey passed using Chromium. The schema and seven Port-related pages reached gold on their automated authoring checks.
- The [Oracle](../../examples/port-federation/oracle.py) compares five collected records and an existing run against independent reads using smaller pages. Add a disposable Port account to establish live evidence.

The first served action test exposed an invalid wire-level effect operation. Port uses uppercase
operation names and the Seikika connector protocol uses lowercase effect names. The Port
connector now retains the upstream operation in its plan and emits a valid Seikika effect.
The acceptance harness retries a preview only when the snapshot fence refuses a request before
acceptance. Once a run is accepted, the harness verifies that exact run ID.
