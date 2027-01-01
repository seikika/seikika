---
title: Seikika connector protocol vs Port Ocean
description: A row-by-row comparison of Port Ocean integrations and the Seikika connector protocol, with pinned sources and an invitation to correct it.
sidebar:
  order: 4
  label: Port Ocean
relationship: protocol
peer: Port Ocean
peer_url: https://github.com/port-labs/ocean
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json
  - https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/README.md
  - https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/integrations/mixins/sync_raw.py
---

What happens if a resync returns a fraction of yesterday's catalog? Port Ocean normally refuses a resync that would delete more than 90% of an integration's entities. An error stops deletion. Port persists cursors and action runs.

Ocean integrations use Python and Port's REST API. Seikika defines a language-neutral protocol that lets the host request one object, set its priority and deadline, and preview, confirm and verify an action.

:::note[Tell us where this is wrong]
This page is written to be corrected. Each cell links to the lines it relies on, at a pinned commit. If a cell is wrong, out of date or unfair to Port Ocean or to Seikika, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Port%20Ocean) with a primary source, or [edit this page](https://github.com/seikika/seikika/edit/main/npm/site/src/content/docs/compare/protocols/port-ocean.md). To check the page with a coding agent, use the prompt below. Corrections that show Seikika should change are the most useful kind.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/port-ocean/ against the primary sources it links, holding claims about Port Ocean and Seikika to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/port-ocean.md and cites your evidence.
```

## Versions compared

- `port-labs/ocean` framework 0.66.0 at [`a7cf416`](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/pyproject.toml#L2-L3). Ocean has no separate protocol version. The contract is its Python API plus Port's REST API, whose schema is not in this repository.
- Seikika connector protocol v1 in [v0.7.0](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md), the first release with action commands ([release notes](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/CHANGELOG.md#070)).

Each row is one question a connector author would ask. "Not specified" means we found nothing in the pinned sources, not that no implementation does it.

## Row by row

| Question | Port Ocean | Seikika |
|---|---|---|
| Scope | Reads (resync, incremental and webhook live events) and action runs through `AbstractExecutor.execute()`. [Executor](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/actions/abstract_executor.py#L11-L156) | Reads and actions on one session: `resync`, `refresh`, `preview` and `run`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L124) |
| Transport and framing | An in-process Python library that calls Port's REST API over HTTPS. No framing of its own. [Entities client](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/clients/port/mixins/entities.py#L177-L250) | One JSON object per LF-terminated line on stdio, 8 MiB per frame. The same messages over authenticated HTTP. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L13-L19), [HTTP](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139) |
| Who drives | A listener: polling Port every 60 s by default, Kafka, a webhook, or once. The integration then loops over every configured kind. [Settings](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/config/settings.py#L379-L437) | The host sends commands to a long-running process. The connector can `open` a command of its own for an event. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L94), [`open`](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L73) |
| Versions and unknown fields | No handshake. Capabilities are declared in `.port/spec.json`. Settings allow extra fields, and action inputs ignore them. [spec.json](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/integrations/github/.port/spec.json#L237), [inputs](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/actions/action_input.py#L10-L30) | `SEIKIKA_CONNECTOR_PROTOCOL` and `register.protocol` select the major protocol version. `welcome` lists features. A connector ignores what it does not know. The host rejects unknown message keys except `x_` ones, and ignores unknown capabilities with a warning. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L7-L9), [negotiation](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L59-L80) |
| Full read and deletions | After a resync, deletes this integration's entities that were not updated. Skipped on any error, or above `entityDeletionThreshold` (0.9). [Sync](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/integrations/mixins/sync_raw.py#L1032-L1089), [applier](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/entities_state_applier/port/applier.py#L87-L136) | `snapshot_complete` per kind. The host deletes what a completed scan omitted, unless that would remove 90% or more of a kind that has more than one record. An explicit `delete` also exists. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L89), [snapshots](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L100), [threshold](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/reconcile.rs#L7-L78) |
| Incremental read and state | Handlers read a timestamp cursor that Ocean persists in Port per kind. A failed run does not advance it. [Cursor store](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/incremental/cursor_store.py#L10-L35) | The connector sends `state {kind, cursor}`. The host keeps it once the command succeeds and returns it as `since` when freshness needs that kind. With `connector_state`, one cursor without a kind returns in `welcome.state`. Both live in memory, so a portal restart forgets them. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L93), [connector state](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L74), [restart](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L82) |
| Read one object on demand | No framework command. Webhook processors handle one event. The GitHub integration adds a refresh action. [Webhook event](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/webhook/webhook_event.py#L175-L190) | `refresh` one kind by `external_ids`, `selector` or `since`. Each requested id gets a `record` or `not_found`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L90) |
| Priorities, concurrency, rate limits | Action workers, a run buffer and per-action caps, plus an optional Redis rate limiter with three tiers. [Execution manager](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/actions/execution_manager.py#L164-L256) | Four priorities, `max_concurrency` and `rate_limit`. While the rate limit is used up, the host sends only interactive work. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L88), [schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json#L113) |
| Deadlines and cancellation | 90 s per webhook event. A newer resync cancels the running one. No deadline or cancel message for action runs. [Webhooks](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/webhook/processor_manager.py#L310-L325), [polling](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/event_listener/polling.py#L149-L212) | Commands carry an RFC 3339 `deadline`. `cancel` names its target. An overdue supervised process is restarted. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L94), [deadlines](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98) |
| Delivery and retries | Runs are claimed with a visibility timeout, then acknowledged. A 409 means another worker owns it. Webhooks retry three times. [Claims](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/clients/port/mixins/actions.py#L78-L92) | Reads are delivered at least once, three times at most. Numbered HTTP batches apply once, in order. An action run is delivered once unless it is marked `idempotent`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98), [batches](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L78), [runs](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122) |
| Errors and one invalid record | Bulk upserts report errors per entity and keep the rest. Failures retry at the end. A transform error skips deletion. [Entities client](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/clients/port/mixins/entities.py#L252-L288) | `complete` carries a status and typed errors. An invalid record is quarantined, the rest of its batch kept, and the command finishes `partial` at best. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L128-L137) |
| Message and record schemas | Port blueprints, and JQ mappings from raw dicts to entities. [Mapping models](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/port_app_config/models.py#L31-L157) | A closed JSON Schema for every message. Record kinds and fields are declared in the portal manifest. [Schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L92) |
| Writes: preview, apply, verify | `execute(run)` with no preview. Long runs store an external ID and report completion from a webhook. The executor reports its own success. [Run updates](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/clients/port/mixins/actions_and_workflow_runs.py#L148-L244) | `preview` returns effects and an opaque `plan`, which the confirm token covers and `run` carries back. An effect nobody confirmed fails the run. The host verifies by refreshing and checking a postcondition. A long run names a record to follow. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L104-L124), [design](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/docs/design/action-runs.md?plain=1#L163-L166) |
| Credentials | Third-party credentials in the integration's config. Port sends encrypted execution properties and, per user, OAuth tokens from a vault. [Decryption](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/actions/utils.py#L37-L84) | Never on the wire. Config arrives at launch, and `identity` holds only `{mode, principal}`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122), [errors](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L137) |
| Remote deployment | Hosted by Port or on premises. Polling and claims are outbound. Webhooks need an inbound port. [Models](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/models.py#L35-L53) | A remote connector posts batches and long-polls for commands, so it needs no inbound port. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139), [redelivery](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L91) |
| Conformance tooling | An integration test harness with a Port mock, and an `on_probe` check. No wire conformance suite. [Harness](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/integration_testing/harness.py#L46-L58) | `seikika connector test` runs the protocol checks. The same kit runs in the browser through WebAssembly. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124), [kit](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/conformance.rs), [workbench](/connector-sandbox/) |
| Ecosystem | 54 integrations at the pin, 11 with actions, not counting a test fixture. [Integrations](https://github.com/port-labs/ocean/tree/a7cf416331fc2efecb1ad66cfc54cc213ae93051/integrations) | A young ecosystem: v0.7.0 has 14 first-party connector crates. SDKs in Rust (reads and actions) and Node, Python and Go (reads). [Crates](https://github.com/seikika/seikika/tree/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124) |

## Where Port Ocean is stronger

- **A guard against mass deletion.** Deletion is skipped after any error, when the previous state is unknown, or when it would remove more than `entityDeletionThreshold` of the entities ([sync](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/integrations/mixins/sync_raw.py#L1032-L1089)). Seikika holds a resync's deletes when they would remove 90% or more of a kind that has more than one record, or when a quarantined message hid an id ([threshold](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/reconcile.rs#L7-L78)). Otherwise it deletes whatever a completed scan omits.
- **Durable state.** Cursors persist in Port ([cursor store](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/incremental/cursor_store.py#L10-L35)), and an unacknowledged action run can be claimed again. Seikika keeps commands and cursors in memory.
- **Breadth.** Ocean has 54 integrations, per-user OAuth identity propagation and a rate limiter shared across pods ([rate limiter](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/rate_limiting/centralized_rate_limiter.py#L1-L6)).
- **Built-in webhooks.** Webhook processing includes retries and backoff ([processor](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/webhook/abstract_webhook_processor.py#L55-L102)).
- **Mapping without code.** Operators reshape raw data with JQ ([models](https://github.com/port-labs/ocean/blob/a7cf416331fc2efecb1ad66cfc54cc213ae93051/port_ocean/core/handlers/port_app_config/models.py#L31-L157)). A Seikika connector emits typed records itself.

## Where Seikika differs, and what it costs

- **The host drives.** Seikika refreshes one object with a priority and a deadline. The cost is that a connector implements a command protocol, where an Ocean handler returns data.
- **Preview, confirm, verify.** Seikika binds the run to the confirmed plan and checks a postcondition. The cost is that each action needs more code than one `execute()`.
- **A language-neutral wire with a conformance kit.** The cost is that Seikika's only SDK with actions is in Rust, while Ocean's Python SDK is mature.
- **Port's processing path.** By default Ocean can hand raw data to Port's own processor, whose code is not public. This page compares only the code in the Ocean repository.

## When to keep Port Ocean

Keep Ocean if Port is your portal, or one of its integrations already covers your sources and your actions do not need a preview or a verified result.

## Try both on the same input

We haven’t run this test yet. Until we do, our comparison rests on the published sources.



Run Ocean's GitHub integration (once listener, with processing in Ocean so reconciliation is visible) and Seikika's GitHub connector against one sandbox organization. Delete one repository and time each.

Then make 95% of repositories disappear from the source and see which side refuses to delete. Restart each mid-resync and note what resumes. Finally, dispatch one workflow through each and compare what a reviewer sees before, during and after.

## Questions we could not settle

If you know the answer, [tell us](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Port%20Ocean).

- Does Port redeliver an acknowledged action run, and what happens after the visibility timeout?
- Does Port's default processing path apply `entityDeletionThreshold` and the skip-on-error rule?
- Can Port cancel an action run in flight? `CANCELLED` exists, but we found no code that sends it.
- Does Port's API reject unknown fields?
