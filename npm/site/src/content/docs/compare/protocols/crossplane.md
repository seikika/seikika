---
title: Seikika connector protocol vs Crossplane managed resources
description: A row-by-row comparison of Crossplane's managed resource reconciler and the Seikika connector protocol, with pinned sources and an invitation to correct it.
sidebar:
  order: 6
  label: Crossplane
relationship: protocol
peer: Crossplane
peer_url: https://github.com/crossplane/crossplane-runtime
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/v0.7.0/crates/seikika-model/schema/connector-messages.schema.json
  - https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go
  - https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/apis/core/v2/policies.go
---

Crossplane has no wire protocol. A provider implements a Go interface (`Observe`, `Create`, `Update`, `Delete`), and Kubernetes stores everything else. It is stronger at what a reconciler does: it keeps correcting drift, survives crashes through annotations, and sets write policy per object. Seikika is for a catalog. Its full scans discover objects nobody declared and delete what has gone. Its actions make one-off changes, and each change is previewed, confirmed and verified once.

:::note[Tell us where this is wrong]
This page is written to be corrected. Each cell links to the lines it relies on, at a pinned commit. If a cell is wrong, out of date or unfair to Crossplane or to Seikika, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Crossplane) with a primary source, or [edit this page](https://github.com/seikika/seikika/edit/main/npm/site/src/content/docs/compare/protocols/crossplane.md). To check the page with a coding agent, use the prompt below. Corrections that show Seikika should change are the most useful kind.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/crossplane/ against the primary sources it links, holding claims about Crossplane and Seikika to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/crossplane.md and cites your evidence.
```

## Versions compared

- `crossplane/crossplane-runtime` at [`1a3c847`](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go) (main, after v2.6.0-rc.0) and `crossplane/crossplane` at [`ced9af6`](https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/README.md). Kubernetes API versions and the Go module version do the versioning. There is no protocol version.
- Seikika connector protocol v1 in [v0.7.0](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md), the first release with action commands ([release notes](https://github.com/seikika/seikika/releases/tag/v0.7.0)).

Each row is one question a connector author would ask. "Not specified" means we found nothing in the pinned sources, not that no implementation does it.

## Row by row

| Question | Crossplane | Seikika |
|---|---|---|
| Scope | Reads and writes, one external resource per managed resource. A policy can make it observe-only. [ExternalClient](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L380-L422), [policies](https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/apis/core/v2/policies.go#L19-L52) | Reads and actions on one session: `resync`, `refresh`, `preview` and `run`. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L84-L124) |
| Transport and framing | No wire protocol: an in-process Go interface. The provider reads and writes through the Kubernetes API. [Reconciler](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L582-L586) | One JSON object per LF-terminated line on stdio, 8 MiB per frame. The same messages over authenticated HTTP. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L13-L19), [HTTP](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L139) |
| Who drives | A reconcile loop per resource, on watch events and every poll interval (1 minute by default). [Poll](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L944-L955), [requeue](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1620-L1639) | The host sends commands to a long-running process. The connector can `open` a command of its own for an event. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L84-L94), [`open`](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L73) |
| Versions and unknown fields | No handshake. Versions come from CRDs and the Go module. A controller declares the policy sets it supports. [Policies](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/policies.go#L55-L110) | `SEIKIKA_CONNECTOR_PROTOCOL` and `register.protocol` select the major protocol version. `welcome` lists features. A connector ignores what it does not know. The host rejects unknown message keys except `x_` ones, and ignores unknown capabilities with a warning. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L7-L9), [negotiation](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L59-L80) |
| Full read and deletions | No list operation: only declared resources are observed. A resource gone from the source is created again. [Create](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1479-L1502) | `snapshot_complete` per kind. The host deletes what a completed scan omitted, unless that would remove 90% or more of a kind that has more than one record. An explicit `delete` also exists. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L89), [snapshots](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L100), [threshold](https://github.com/seikika/seikika/blob/v0.7.0/crates/seikika-connect-core/src/reconcile.rs#L7-L78) |
| Incremental read and state | None. Every resource is observed again on each poll. State lives in the Kubernetes object and its annotations. [Annotations](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/meta/meta.go#L34-L56) | The connector sends `state {kind, cursor}`. The host keeps it once the command succeeds and returns it as `since` when freshness needs that kind. With `connector_state`, one cursor without a kind returns in `welcome.state`. Both live in memory, so a portal restart forgets them. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L93), [connector state](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L74), [restart](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L82) |
| Read one object on demand | Per object: changing the `reconcile-requested-at` annotation forces a reconcile. [Annotation](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/meta/meta.go#L60-L76), [handling](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1060-L1084) | `refresh` one kind by `external_ids`, `selector` or `since`. Each requested id gets a `record` or `not_found`. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L90) |
| Priorities, concurrency, rate limits | One concurrent reconcile by default. Requeues average 1 per second with a burst of 10, plus backoff and jitter. No priorities. [Options](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/controller/options.go#L34-L61), [rate limiter](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/ratelimiter/default.go#L29-L44) | Four priorities, `max_concurrency` and `rate_limit`. While the rate limit is used up, the host sends only interactive work. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L88), [schema](https://github.com/seikika/seikika/blob/v0.7.0/crates/seikika-model/schema/connector-messages.schema.json#L113) |
| Deadlines and cancellation | One minute in total for the external calls of each reconcile. A pause annotation stops reconciles. [Timeout](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L726-L729), [pause](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1047-L1058) | Commands carry an RFC 3339 `deadline`. `cancel` names its target. An overdue supervised process is restarted. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L94), [deadlines](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L98) |
| Delivery and retries | Level-triggered and retried on requeue. Every call should be idempotent. An incomplete create with a non-deterministic name stops the reconciler. [Incomplete create](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1192-L1206) | Reads are delivered at least once, three times at most. Numbered HTTP batches apply once, in order. An action run is delivered once unless it is marked `idempotent`. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L98), [batches](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L78), [runs](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L122) |
| Errors and one invalid record | A `ReconcileError` on the `Synced` condition and an event, per resource. [Observe error](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1290-L1306) | `complete` carries a status and typed errors. An invalid record is quarantined, the rest of its batch kept, and the command finishes `partial` at best. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L128-L137) |
| Message and record schemas | One CRD per kind: `spec.forProvider`, `status.atProvider`, `Ready` and `Synced`. [Conditions](https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/apis/core/v2/condition.go#L28-L36) | A closed JSON Schema for every message. Record kinds and fields are declared in the portal manifest. [Schema](https://github.com/seikika/seikika/blob/v0.7.0/crates/seikika-model/schema/connector-messages.schema.json), [spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L92) |
| Writes: preview, apply, verify | No preview. `Observe` reports whether the resource is up to date, `Update` follows, and the next `Observe` verifies. [Update](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1655-L1710) | `preview` returns effects and an opaque `plan`, which the confirm token covers and `run` carries back. An effect nobody confirmed fails the run. The host verifies by refreshing and checking a postcondition. A long run names a record to follow. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L104-L124), [design](https://github.com/seikika/seikika/blob/v0.7.0/docs/design/action-runs.md?plain=1#L163-L166) |
| Credentials | A ProviderConfig names a source: a Secret, an injected identity, the environment or a file. [Credentials](https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/apis/core/v2/resource.go#L240-L267) | Never on the wire. Config arrives at launch, and `identity` holds only `{mode, principal}`. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L122), [errors](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L137) |
| Remote deployment | The provider runs as a Deployment in the cluster and connects out. [Runtime](https://github.com/crossplane/crossplane/blob/ced9af6c684dc659f8b20468feb4f30595ddf279/internal/controller/pkg/runtime/runtime_provider.go#L151-L213) | A remote connector posts batches and long-polls for commands, so it needs no inbound port. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L139), [redelivery](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L91) |
| Conformance tooling | Runtime mocks, and `uptest`, which applies examples to a cluster and waits for conditions. No protocol to conform to. [uptest](https://github.com/crossplane/uptest/blob/5c8d996c9abbd42eede32f8cc3752b2ad18affb7/README.md?plain=1#L9-L14) | `seikika connector test` runs the protocol checks. The same kit runs in the browser through WebAssembly. [Spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L124), [kit](https://github.com/seikika/seikika/blob/v0.7.0/crates/seikika-connect-core/src/conformance.rs), [workbench](/connector-sandbox/) |
| Ecosystem | Official AWS, Azure and GCP providers, and Upjet claims 50+ community providers. [Upjet](https://github.com/crossplane/upjet/blob/9bbe68da9b46cd56a9bbae0baf3c2eb62dec9e14/README.md?plain=1#L20-L25) | A young ecosystem: v0.7.0 has 14 first-party connector crates. SDKs in Rust (reads and actions) and Node, Python and Go (reads). [Crates](https://github.com/seikika/seikika/tree/v0.7.0/crates), [spec](https://github.com/seikika/seikika/blob/v0.7.0/extensions/connectors/v1.md#L124) |

## Where Crossplane is stronger

- **It keeps fixing drift.** Every poll observes and then creates or updates as needed ([update](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1655-L1710)). A Seikika action runs once.
- **It survives crashes.** A pending annotation is written before `Create`, and an incomplete create with a non-deterministic name stops the reconciler ([incomplete](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1192-L1206)). Seikika fails an interrupted run with its effect unknown.
- **Write policy per object.** The policies include observe-only, no-delete and import modes ([policies](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/policies.go#L55-L110)).
- **Eventual consistency.** A grace period stops a just-created resource looking missing ([grace](https://github.com/crossplane/crossplane-runtime/blob/1a3c8477bfc11b70407ca81988d92a8930d83ae9/pkg/reconciler/managed/reconciler.go#L1324-L1334)).
- **Kubernetes for free.** RBAC, audit, `kubectl` and GitOps tooling apply without extra work.

## Where Seikika differs, and what it costs

- **Discovery.** A full Seikika scan finds objects nobody declared and deletes those that have gone. The cost is that the portal stores a copy of the whole catalog.
- **A preview before the write.** A reviewer sees effects, warnings and blockers, and the run must stay within them. The cost is that verification is a single postcondition check after the run. Nothing keeps the object converged afterwards.
- **Any language, outside Kubernetes.** A connector can be written in any language and runs without a cluster. The cost is that Seikika gets no RBAC, audit or `kubectl` from Kubernetes.

## When to keep Crossplane

Keep Crossplane when the goal is to own cloud resources and keep them converged from Kubernetes. A Seikika action makes one change per run and leaves drift correction to a reconciler.

## Try both on the same input

We have not run this evaluation. It is a proposal, and its results would replace the claims above. Point an observe-only GitHub provider and Seikika's GitHub connector at the same three repositories. Delete one outside both tools and time how long each takes to report it, and what each shows. Create a fourth outside both and see which finds it. Then change one setting through a managed resource and through a Seikika action, and compare what a reviewer could see before the write.

## Questions we could not settle

If you know the answer, [tell us](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20Crossplane).

- Are management policies on by default in Crossplane v2? The runtime gates them behind an option.
- Can anything prioritize reconciles, for example a user waiting over background polling?
- Is there a pinnable count of providers, such as a marketplace index in Git?
- How are unknown fields in provider CRDs treated: structural pruning in every case?
