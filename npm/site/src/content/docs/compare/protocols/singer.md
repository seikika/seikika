---
title: Seikika connector protocol vs Singer
description: A row-by-row comparison of the Singer specification and the Seikika connector protocol, with pinned sources and an invitation to correct it.
sidebar:
  order: 3
  label: Singer
relationship: protocol
peer: Singer
peer_url: https://github.com/singer-io/getting-started
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json
  - https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md
  - https://github.com/singer-io/singer-python/blob/f9c3c1870d13eb32684896f20373846606b33a31/singer/messages.py
---

Singer is the simplest protocol on this list. A tap prints JSON lines and a target reads them. Singer is the easiest to implement: a tap can be a shell script, and taps and targets compose with a pipe. Seikika uses a two-way session because a portal needs to ask for one object now, know when a scan is complete so it can delete, bound work with deadlines, and run actions. A Seikika connector takes its author more work than a Singer tap.

:::note[Tell us where this is wrong]
This page is written to be corrected. Each cell links to the lines it relies on, at a pinned commit. If a cell is wrong, out of date or unfair to Singer or to Seikika, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Singer) with a primary source, or [edit this page](https://github.com/seikika/seikika/edit/main/npm/site/src/content/docs/compare/protocols/singer.md). To check the page with a coding agent, use the prompt below. Corrections that show Seikika should change are the most useful kind.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/singer/ against the primary sources it links, holding claims about Singer and Seikika to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/singer.md and cites your evidence.
```

## Versions compared

- Singer specification 0.3.0 in `singer-io/getting-started` at [`f795829`](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md).
- Reference library `singer-python` 6.9.0 at [`f9c3c18`](https://github.com/singer-io/singer-python/blob/f9c3c1870d13eb32684896f20373846606b33a31/singer/messages.py).
- Seikika connector protocol v1 in [v0.7.0](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md), the first release with action commands ([release notes](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/CHANGELOG.md#070)).

Each row is one question a connector author would ask. "Not specified" means we found nothing in the pinned sources, not that no implementation does it.

## Row by row

| Question | Singer | Seikika |
|---|---|---|
| Scope | Taps read and targets load. Only taps have a specification. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L5-L15) | Reads and actions on one session: `resync`, `refresh`, `preview` and `run`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L124) |
| Transport and framing | JSON per line on stdout. Config, state and catalog arrive as files. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L19-L31) | One JSON object per LF-terminated line on stdio, 8 MiB per frame. The same messages over authenticated HTTP. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L13-L19), [HTTP](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139) |
| Who drives | The tap, one way, from start to exit. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L5-L8) | The host sends commands to a long-running process. The connector can `open` a command of its own for an event. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L94), [`open`](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L73) |
| Versions and unknown fields | No protocol version. Taps use semver. The spec permits any message type, case-insensitively, but `singer-python` is case-sensitive and ignores unknown types. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L102-L103), [versions](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L216-L223), [library](https://github.com/singer-io/singer-python/blob/f9c3c1870d13eb32684896f20373846606b33a31/singer/messages.py#L177-L218) | `SEIKIKA_CONNECTOR_PROTOCOL` and `register.protocol` select the major protocol version. `welcome` lists features. A connector ignores what it does not know. The host rejects unknown message keys except `x_` ones, and ignores unknown capabilities with a warning. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L7-L9), [negotiation](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L59-L80) |
| Full read and deletions | `FULL_TABLE` replication. Deletion is not specified. `ACTIVATE_VERSION` is experimental. [Sync modes](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SYNC_MODE.md?plain=1#L24-L29), [library](https://github.com/singer-io/singer-python/blob/f9c3c1870d13eb32684896f20373846606b33a31/singer/messages.py#L137-L151) | `snapshot_complete` per kind. The host deletes what a completed scan omitted, unless that would remove 90% or more of a kind that has more than one record. An explicit `delete` also exists. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L89), [snapshots](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L100), [threshold](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/reconcile.rs#L7-L78) |
| Incremental read and state | The tap owns the `STATE` value and its bookmarks. The runner saves it for the next run. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L194-L203), [state](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/CONFIG_AND_STATE.md?plain=1#L37-L41) | The connector sends `state {kind, cursor}`. The host keeps it once the command succeeds and returns it as `since` when freshness needs that kind. With `connector_state`, one cursor without a kind returns in `welcome.state`. Both live in memory, so a portal restart forgets them. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L93), [connector state](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L74), [restart](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L82) |
| Read one object on demand | Not specified. [Sync modes](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SYNC_MODE.md?plain=1#L32-L42) | `refresh` one kind by `external_ids`, `selector` or `since`. Each requested id gets a `record` or `not_found`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L90) |
| Priorities, concurrency, rate limits | Not specified. Taps should limit themselves. [Best practices](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/BEST_PRACTICES.md?plain=1#L6-L17) | Four priorities, `max_concurrency` and `rate_limit`. While the rate limit is used up, the host sends only interactive work. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L88), [schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json#L113) |
| Deadlines and cancellation | Not specified. | Commands carry an RFC 3339 `deadline`. `cancel` names its target. An overdue supervised process is restarted. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L94), [deadlines](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98) |
| Delivery and retries | No guarantee. A tap emits state after processing records, so a rerun can repeat them. [State](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/CONFIG_AND_STATE.md?plain=1#L72-L76) | Reads are delivered at least once, three times at most. Numbered HTTP batches apply once, in order. An action run is delivered once unless it is marked `idempotent`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98), [batches](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L78), [runs](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122) |
| Errors and one invalid record | No error message type: a tap exits non-zero. Targets should validate records. [Best practices](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/BEST_PRACTICES.md?plain=1#L51-L58), [discovery](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/DISCOVERY_MODE.md?plain=1#L45-L46) | `complete` carries a status and typed errors. An invalid record is quarantined, the rest of its batch kept, and the command finishes `partial` at best. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L128-L137) |
| Message and record schemas | `SCHEMA` messages with `key_properties` and `bookmark_properties`, and a discovery catalog. No machine-readable schema for the messages. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L141-L164) | A closed JSON Schema for every message. Record kinds and fields are declared in the portal manifest. [Schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L92) |
| Writes: preview, apply, verify | Targets load data only. No preview or verification. [Running](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/RUNNING_AND_DEVELOPING.md?plain=1#L245-L251) | `preview` returns effects and an opaque `plan`, which the confirm token covers and `run` carries back. An effect nobody confirmed fails the run. The host verifies by refreshing and checking a postcondition. A long run names a record to follow. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L104-L124), [design](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/docs/design/action-runs.md?plain=1#L163-L166) |
| Credentials | In the config file, which a tap may write back. [Spec](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/SPEC.md?plain=1#L38-L46) | Never on the wire. Config arrives at launch, and `identity` holds only `{mode, principal}`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122), [errors](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L137) |
| Remote deployment | Not specified: a local pipe. | A remote connector posts batches and long-polls for commands, so it needs no inbound port. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139), [redelivery](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L91) |
| Conformance tooling | `singer-check-tap` validates a tap's output. [singer-tools](https://github.com/singer-io/singer-tools/blob/46dd5356e350ed57739218a69cee83f5b3c20543/README.md?plain=1#L24-L47) | `seikika connector test` runs the protocol checks. The same kit runs in the browser through WebAssembly. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124), [kit](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/conformance.rs), [workbench](/connector-sandbox/) |
| Ecosystem | Meltano Hub lists 655 extractors and 50 loaders (a secondary source). [Hub](https://github.com/meltano/hub/tree/6f59eda0593c5331c454f10b5767970f89b6733e) | A young ecosystem: v0.7.0 has 14 first-party connector crates. SDKs in Rust (reads and actions) and Node, Python and Go (reads). [Crates](https://github.com/seikika/seikika/tree/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124) |

## Where Singer is stronger

- **Ease of implementation.** A tap can be a few `printf` lines ([guide](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/RUNNING_AND_DEVELOPING.md?plain=1#L162-L168)). A Seikika connector must register, acknowledge commands and complete them.
- **Composability.** Any tap pipes into any target. Seikika connectors talk only to a Seikika host.
- **Ecosystem.** Hundreds of taps and targets, most maintained outside any one vendor.
- **State survives restarts.** The state file is the runner's to keep ([state](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/CONFIG_AND_STATE.md?plain=1#L33-L35)). Seikika forgets cursors when the portal restarts.
- **Field selection.** The discovery catalog lets an operator pick streams and fields ([discovery](https://github.com/singer-io/getting-started/blob/f795829cf36565d10c79a454f65533e9f3454f0e/docs/DISCOVERY_MODE.md?plain=1#L99-L171)). Seikika maps fields in the portal manifest instead.

## Where Seikika differs, and what it costs

- **The host can ask.** Seikika sends `refresh` for one object, with a priority and a deadline. The cost is that the connector reads stdin as well as writing stdout.
- **Deletions from a completed scan.** The cost is that the connector must report when a kind's scan is complete, and must not report it after a partial read.
- **Typed errors and quarantine.** One invalid record is dropped and reported, and the rest of the batch is kept. A Singer tap can only exit. The cost is more bookkeeping in the host.
- **Actions with preview and verification.** Singer does not write back to sources at all.

## When to keep Singer

Keep Singer when you need a one-way extract into a warehouse and an existing tap covers the source. Writing a Seikika connector for that is more work and buys nothing a pipeline needs.

## Try both on the same input

We have not run this evaluation. It is a proposal, and its results would replace the claims above. Run `tap-github | target-jsonl` and Seikika's GitHub connector against the same sandbox organization. Edit one issue and delete one label, then rerun each with its state and compare what changed in the output. Finally, make the source return one malformed record and run `singer-check-tap` and `seikika connector test`, and note what each reports.

## Questions we could not settle

If you know the answer, [tell us](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Singer).

- Are message types case-sensitive? The specification and `singer-python` disagree.
- Are `ACTIVATE_VERSION` and `BATCH` part of the specification, or library extensions?
- Does "processed" in the state guidance mean durably committed by the target?
- Is there a canonical count of maintained taps and targets?
- Is specification 0.3.0 still maintained, and by whom?
