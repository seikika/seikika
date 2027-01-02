---
title: Connector protocols compared
description: One grid comparing the Seikika connector protocol with Airbyte, Singer, Port Ocean, Backstage, Crossplane, Terraform, MCP and LSP, with a page for each and an invitation to correct them.
sidebar:
  order: 1
  label: Overview
relationship: protocol
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/crates/seikika-model/schema/connector-messages.schema.json
---

A portal might need to discover every repository, refresh one of them on demand and ask a user to confirm a change. Seikika supports those operations in one connector session.

Compare the eight approaches below by the operation you need. Each comparison includes a table, pinned sources, reasons to keep the alternative and a small evaluation you can run.

No other protocol here combines these four Seikika features:

- a language-neutral wire on which the host sends commands with priorities and deadlines
- a completion marker per record kind
- quarantine of one bad record
- actions whose run is bound to a confirmed preview

Seikika is weaker in five areas:

- **Durable state.** Airbyte, Port Ocean, Backstage and Crossplane persist cursors or runs. Seikika keeps commands and cursors in memory, so a portal restart fails in-flight work and forces a resync.
- **Guarding deletions.** By default Port Ocean refuses a resync that would delete more than 90% of an integration's entities, and it skips deletion after any error. Backstage's incremental module can apply a removal threshold too. Seikika holds deletes only when a resync would remove 90% or more of a kind that has more than one record, or when a quarantined record hid an id. Otherwise it deletes whatever a completed scan omits.
- **Checking writes.** Terraform Core checks every apply against its plan for every provider. Seikika relies on a postcondition each action defines.
- **Remote authorization.** MCP standardizes OAuth 2.1 for remote servers. Seikika's remote transport authenticates the connector and nothing more.
- **Ecosystem.** Every alternative here has more connectors, SDKs or users.

:::note[Tell us where this is wrong]
We published these comparisons to be corrected. If a cell is wrong, out of date, or unfair to either side, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20overview) with a link to the protocol's own specification or source at a version. If you think Seikika's protocol should change instead, say so in the same issue. Missing a protocol you would compare with? Ask for it there too.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/ against each protocol's page and the primary sources those pages link, holding claims about every protocol, Seikika included, to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/index.md and cites your evidence.
```

## How to read the grid

Cells are short. Each protocol's page has the detail and the sources. "Not specified" means the pinned specification or source says nothing, not that no implementation does it. "Not applicable" means the protocol solves a different problem. Backstage, Port Ocean and Crossplane are frameworks rather than wire protocols. Their pages compare the contract a connector author writes code against.

## Shape

What each protocol is for, and who starts the work.

| Protocol | Reads | Writes | Who drives | Transport |
|---|---|---|---|---|
| **Seikika** | Yes | Actions | Host sends commands | stdio lines; HTTP long-poll |
| [Airbyte](/compare/protocols/airbyte/) | Yes | Destinations load | One run per command | stdio JSON; socket protobuf |
| [Singer](/compare/protocols/singer/) | Yes | Targets load | Tap, one way | stdout JSON lines |
| [Port Ocean](/compare/protocols/port-ocean/) | Yes | Action runs | Listener, then the integration | Python library; Port REST |
| [Backstage](/compare/protocols/backstage/) | Providers | Scaffolder actions | Provider | In-process TypeScript |
| [Crossplane](/compare/protocols/crossplane/) | Observe | Create, update, delete | Reconcile loop | Go interface; Kubernetes API |
| [Terraform](/compare/protocols/terraform/) | Yes | Plan and apply | Core, per CLI run | Local gRPC |
| [MCP](/compare/protocols/mcp/) | Resources | Tools | Client | JSON-RPC on stdio or HTTP |
| [LSP](/compare/protocols/lsp/) | Editor features | Workspace edits | Both sides | JSON-RPC with headers |

## Reading

How a portal learns what changed and what is gone.

| Protocol | Deletions | Incremental | One object now | Deadlines |
|---|---|---|---|---|
| **Seikika** | Completed scan with a 90% hold, or delete | Host-kept cursor, in memory | `refresh` by id | Per command |
| [Airbyte](/compare/protocols/airbyte/) | Overwrite or CDC | Source state, confirmed by destination | No | Heartbeat timeout |
| [Singer](/compare/protocols/singer/) | Not specified | Tap bookmarks in a state file | No | No |
| [Port Ocean](/compare/protocols/port-ocean/) | After resync, with a threshold | Cursor persisted in Port | Webhooks only | Webhooks only |
| [Backstage](/compare/protocols/backstage/) | `full` mutation | `delta`; cursors in a module | Reprocesses stored data | Task timeout |
| [Crossplane](/compare/protocols/crossplane/) | No discovery | Re-observes each poll | Annotation | 1 minute per reconcile |
| [Terraform](/compare/protocols/terraform/) | Only objects in state | Re-reads all state | `ReadResource` | Stop only |
| [MCP](/compare/protocols/mcp/) | No end marker | Events extension (beta) | `resources/read` | Cancel only |
| [LSP](/compare/protocols/lsp/) | Not applicable | Result ids | Per document | Cancel only |

## Acting

What a reviewer sees before a change, and how the result is checked.

| Protocol | Preview | Apply bound to it | Result checked | Long-running work |
|---|---|---|---|---|
| **Seikika** | Yes | Yes, by plan digest | Postcondition refresh | Tracked record |
| [Airbyte](/compare/protocols/airbyte/) | No | No | No | Job |
| [Singer](/compare/protocols/singer/) | No | No | No | No |
| [Port Ocean](/compare/protocols/port-ocean/) | No | No | Executor reports | External id and webhook |
| [Backstage](/compare/protocols/backstage/) | Dry run | No | No | Durable task |
| [Crossplane](/compare/protocols/crossplane/) | No | No | Next observe | Polling |
| [Terraform](/compare/protocols/terraform/) | Plan | Yes, checked by Core | Core compares to plan | Apply blocks; actions stream progress |
| [MCP](/compare/protocols/mcp/) | Not in core | No | No | Tasks extension (beta) |
| [LSP](/compare/protocols/lsp/) | Edit shown to user | Document version, if supported | `applied` result | Progress |

## Operating

What it takes to run and trust a connector.

| Protocol | Versions | One bad record | Credentials on the wire | Conformance |
|---|---|---|---|---|
| **Seikika** | `register` and `welcome` | Quarantined; batch kept | Never | Protocol kit, CLI and browser |
| [Airbyte](/compare/protocols/airbyte/) | `protocol_version` in spec | Docs disagree | In config | Acceptance tests |
| [Singer](/compare/protocols/singer/) | Tap semver only | Tap exits | In config file | `singer-check-tap` |
| [Port Ocean](/compare/protocols/port-ocean/) | Static `spec.json` | Per entity; rest kept | In config, plus encrypted run secrets | Test harness |
| [Backstage](/compare/protocols/backstage/) | npm semver | Whole mutation fails | In process | Mocks |
| [Crossplane](/compare/protocols/crossplane/) | CRD versions | Per resource | ProviderConfig | `uptest` |
| [Terraform](/compare/protocols/terraform/) | Major version and capabilities | Per-instance diagnostic | Config over local mTLS | Lifecycle tests |
| [MCP](/compare/protocols/mcp/) | Version on every request | Not specified | OAuth 2.1 over HTTP | Conformance suite |
| [LSP](/compare/protocols/lsp/) | `initialize` capabilities | Not applicable | Not applicable | None found |

## Versions compared

| Protocol | Version | Checked |
|---|---|---|
| Seikika | Connector protocol v1 in [v0.7.0](https://github.com/seikika/seikika/blob/3a88a670163b89cfa2a4a38e8fb06dec5a289704/CHANGELOG.md#070) | 2026-12-08 |
| [Airbyte](/compare/protocols/airbyte/) | Protocol 0.19.0 (YAML 0.3.2) | 2026-12-05 |
| [Singer](/compare/protocols/singer/) | Specification 0.3.0 | 2026-12-05 |
| [Port Ocean](/compare/protocols/port-ocean/) | Framework 0.66.0 | 2026-12-05 |
| [Backstage](/compare/protocols/backstage/) | 1.58.0-next.1 | 2026-12-05 |
| [Crossplane](/compare/protocols/crossplane/) | crossplane-runtime v2 (main) | 2026-12-05 |
| [Terraform](/compare/protocols/terraform/) | Plugin protocol 6.11, Terraform 1.17.3 | 2026-12-05 |
| [MCP](/compare/protocols/mcp/) | 2026-07-28 | 2026-12-05 |
| [LSP](/compare/protocols/lsp/) | 3.18 | 2026-12-05 |

## Not yet compared

Kafka Connect, Debezium, Pulumi providers and OpenLineage are candidates. [Ask for one](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20new%20protocol) and say what decision the comparison would help you make.
