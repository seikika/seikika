---
title: Seikika connector protocol vs the Terraform plugin protocol
description: A row-by-row comparison of the Terraform plugin protocol and the Seikika connector protocol, with pinned sources and an invitation to correct it.
sidebar:
  order: 7
  label: Terraform
relationship: protocol
peer: Terraform
peer_url: https://github.com/hashicorp/terraform/tree/main/docs/plugin-protocol
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json
  - https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto
  - https://github.com/hashicorp/go-plugin/blob/415e29b9562b51ba63782ecbd719927b022c43eb/README.md
---

Who checks that the change matched the plan? Terraform Core verifies each apply against the plan for every provider and resource. It starts a provider process for a plan or apply and communicates over gRPC. Terraform offers a large provider catalog and typed, versioned schemas with state migration.

Seikika keeps a session open and can schedule requests with deadlines, use cursors and connect remotely. A digest ties each action to its preview. The action author defines the condition that verifies the result.

:::note[Tell us where this is wrong]
This page is written to be corrected. Each cell links to the lines it relies on, at a pinned commit. If a cell is wrong, out of date or unfair to Terraform or to Seikika, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Terraform) with a primary source, or [edit this page](https://github.com/seikika/seikika/edit/main/npm/site/src/content/docs/compare/protocols/terraform.md). To check the page with a coding agent, use the prompt below. Corrections that show Seikika should change are the most useful kind.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/terraform/ against the primary sources it links, holding claims about Terraform and Seikika to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/terraform.md and cites your evidence.
```

## Versions compared

- Plugin protocol 6.11 (and 5.10) at the Terraform v1.17.3 tag, [`ae1d170`](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L4-L19). Its README says only `.proto` files in release tags are official. The startup handshake comes from `hashicorp/go-plugin` at [`415e29b`](https://github.com/hashicorp/go-plugin/blob/415e29b9562b51ba63782ecbd719927b022c43eb/README.md). Terraform's README says it is not otherwise documented.
- Seikika connector protocol v1 in [v0.7.0](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md), the first release with action commands ([release notes](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/CHANGELOG.md#070)).

Each row is one question a connector author would ask. "Not specified" means we found nothing in the pinned sources, not that no implementation does it.

## Row by row

| Question | Terraform | Seikika |
|---|---|---|
| Scope | Reads and writes: resources (read, plan, apply, import), data sources, list resources, ephemeral resources, functions and actions. [Service](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L350-L430) | Reads and actions on one session: `resync`, `refresh`, `preview` and `run`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L124) |
| Transport and framing | gRPC over a local Unix socket (TCP on Windows). Values travel as msgpack or JSON. [DynamicValue](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L28-L33), [listener](https://github.com/hashicorp/go-plugin/blob/415e29b9562b51ba63782ecbd719927b022c43eb/server.go#L528-L534) | One JSON object per LF-terminated line on stdio, 8 MiB per frame. The same messages over authenticated HTTP. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L13-L19), [HTTP](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139) |
| Who drives | Core, during each CLI plan or apply. No standing scheduler. [README](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/README.md?plain=1#L29-L44) | The host sends commands to a long-running process. The connector can `open` a command of its own for an event. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L84-L94), [`open`](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L73) |
| Versions and unknown fields | A magic cookie and version list in the environment. The plugin answers on stdout. Capabilities are sent per call, and proto3 ignores unknown fields. [Negotiation](https://github.com/hashicorp/go-plugin/blob/415e29b9562b51ba63782ecbd719927b022c43eb/server.go#L144-L166), [capabilities](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L280-L328) | `SEIKIKA_CONNECTOR_PROTOCOL` and `register.protocol` select the major protocol version. `welcome` lists features. A connector ignores what it does not know. The host rejects unknown message keys except `x_` ones, and ignores unknown capabilities with a warning. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L7-L9), [negotiation](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L59-L80) |
| Full read and deletions | `ListResource` streams identities. Deletion is noticed only for objects already in state, when a read returns null. [ListResource](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L881-L911), [drift](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/terraform/context_plan.go#L1240-L1258) | `snapshot_complete` per kind. The host deletes what a completed scan omitted, unless that would remove 90% or more of a kind that has more than one record. An explicit `delete` also exists. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L89), [snapshots](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L100), [threshold](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/reconcile.rs#L7-L78) |
| Incremental read and state | No cursor: each plan reads every object in state. Core owns state. A provider's private blob is stored with it. [ReadResource](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L621-L647) | The connector sends `state {kind, cursor}`. The host keeps it once the command succeeds and returns it as `since` when freshness needs that kind. With `connector_state`, one cursor without a kind returns in `welcome.state`. Both live in memory, so a portal restart forgets them. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L93), [connector state](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L74), [restart](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L82) |
| Read one object on demand | `ReadResource` reads one instance, and `ImportResourceState` imports by ID or identity. [Import](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L721-L743) | `refresh` one kind by `external_ids`, `selector` or `since`. Each requested id gets a `record` or `not_found`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L90) |
| Priorities, concurrency, rate limits | Core walks the graph 10 operations at a time by default. No priorities or rate-limit fields. [Parallelism](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/command/command.go#L42) | Four priorities, `max_concurrency` and `rate_limit`. While the rate limit is used up, the host sends only interactive work. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L88), [schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json#L113) |
| Deadlines and cancellation | `StopProvider` asks a provider to halt. No per-call deadline was found. [Stop](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/providers/provider.go#L63-L73) | Commands carry an RFC 3339 `deadline`. `cancel` names its target. An overdue supervised process is restarted. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L94), [deadlines](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98) |
| Delivery and retries | Unary calls over a local connection. Retries are not specified. A failed create leaves the object tainted. [Taint](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/terraform/node_resource_apply_instance.go#L470-L475) | Reads are delivered at least once, three times at most. Numbered HTTP batches apply once, in order. An action run is delivered once unless it is marked `idempotent`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L98), [batches](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L78), [runs](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122) |
| Errors and one invalid record | `Diagnostic`s with severity and attribute path on every response. An object that does not fit its schema is an error for that instance. [Diagnostic](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L35-L45), [check](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/terraform/node_resource_abstract_instance.go#L761-L770) | `complete` carries a status and typed errors. An invalid record is quarantined, the rest of its batch kept, and the command finishes `partial` at best. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L128-L137) |
| Message and record schemas | Typed, versioned schemas with `sensitive` and `write_only`. `UpgradeResourceState` migrates saved state. [Schema](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L152-L222), [upgrade](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L506-L540) | A closed JSON Schema for every message. Record kinds and fields are declared in the portal manifest. [Schema](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L92) |
| Writes: preview, apply, verify | Plan returns the planned state. Apply receives it back, and Core rejects results that differ. Actions stream progress. [Plan](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L649-L687), [check](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/terraform/node_resource_abstract_instance.go#L2882-L2914) | `preview` returns effects and an opaque `plan`, which the confirm token covers and `run` carries back. An effect nobody confirmed fails the run. The host verifies by refreshing and checking a postcondition. A long run names a record to follow. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L104-L124), [design](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/docs/design/action-runs.md?plain=1#L163-L166) |
| Credentials | Provider configuration, which can hold secrets, over automatic local mTLS. Ephemeral and write-only values are not stored. [Configure](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L610-L619), [mTLS](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/command/meta_providers.go#L462-L474) | Never on the wire. Config arrives at launch, and `identity` holds only `{mode, principal}`. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L122), [errors](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L137) |
| Remote deployment | Local only: go-plugin says plugins over a real network are not supported. [go-plugin](https://github.com/hashicorp/go-plugin/blob/415e29b9562b51ba63782ecbd719927b022c43eb/README.md?plain=1#L11-L13) | A remote connector posts batches and long-polls for commands, so it needs no inbound port. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L139), [redelivery](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L91) |
| Conformance tooling | `terraform-plugin-testing` runs real plan, apply, refresh and destroy cycles. No protocol conformance suite was found. [Testing](https://github.com/hashicorp/terraform-plugin-testing/blob/820f18f7e2c2817751e06bf90c73a3b775186a0a/README.md?plain=1#L5-L6) | `seikika connector test` runs the protocol checks. The same kit runs in the browser through WebAssembly. [Spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124), [kit](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-connect-core/src/conformance.rs), [workbench](/connector-sandbox/) |
| Ecosystem | 4,893 provider entries in the OpenTofu registry repository. The Terraform Registry was not reachable to count. [Registry](https://github.com/opentofu/registry/tree/8bee7292cb92bc73e709dfca071b2e266261286a/providers) | A young ecosystem: v0.7.0 has 14 first-party connector crates. SDKs in Rust (reads and actions) and Node, Python and Go (reads). [Crates](https://github.com/seikika/seikika/tree/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates), [spec](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md#L124) |

## Where Terraform is stronger

- **Every apply is checked against its plan, for every provider.** Core fails with "Provider produced inconsistent result after apply" ([check](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/internal/terraform/node_resource_abstract_instance.go#L2882-L2914)). Seikika's check is a postcondition each action defines.
- **Typed, versioned schemas with migration,** plus sensitive and write-only attributes ([schema](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L152-L222), [upgrade](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L506-L540)). Seikika has no migration step for record kinds.
- **Ecosystem and a lifecycle test harness** ([testing](https://github.com/hashicorp/terraform-plugin-testing/blob/820f18f7e2c2817751e06bf90c73a3b775186a0a/README.md?plain=1#L5-L6)).
- **Immutable released protocol files and negotiated major versions** ([README](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/README.md?plain=1#L61-L82)).
- **Deferral.** A provider can defer a change whose configuration is not yet known ([deferred](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L330-L348)).

## Where Seikika differs, and what it costs

- **A long-running scheduler.** Seikika has priorities, deadlines, cursors and rate-limit feedback, where Terraform Core runs once per CLI command. The cost is a larger message set than request-response RPCs.
- **Remote connectors.** Seikika's HTTP long-poll runs across a network. The cost is that Seikika must secure that path itself.
- **No credentials on the wire.** The cost is that each connector must find its own credentials.
- **Action previews.** Terraform's `PlanAction` returns only diagnostics and a deferral, and `InvokeAction` resends the configuration with no plan ([actions](https://github.com/hashicorp/terraform/blob/ae1d170d0a48b0b5f70666c43d6d190c9ca49b55/docs/plugin-protocol/tfplugin6.proto#L1042-L1082)). Seikika binds the run to the previewed plan. Terraform's *resource* plans are bound more strongly than either.

## When to keep Terraform

Keep Terraform for infrastructure lifecycle with reviewed plans. Its plan-apply consistency check and provider coverage are ahead of Seikika's.

## Try both on the same input

We haven’t run this test yet. Until we do, our comparison rests on the published sources.



Point the Terraform GitHub provider and Seikika's GitHub connector at the same repositories. Delete one outside both tools and compare `terraform plan -refresh-only` with a Seikika resync. Add one outside both and see whether `terraform query` (where the provider implements list resources) or a Seikika full scan finds it.

Then save a Terraform plan, change the repository outside Terraform, apply, and note what blocks it. Do the same with a Seikika preview and run.

## Questions we could not settle

If you know the answer, [tell us](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Terraform).

- Is the handshake specified anywhere other than go-plugin's source?
- Does Core ever retry a failed call, or set a deadline per call?
- How do `PlanAction` and `InvokeAction` connect? A field comment says "response from the plan".
- How many published providers implement `ListResource`?
- What is the Terraform Registry's own provider count?
