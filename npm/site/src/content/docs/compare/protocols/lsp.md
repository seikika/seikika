---
title: Seikika connector protocol vs the Language Server Protocol
description: A row-by-row comparison of the Language Server Protocol 3.18 and the Seikika connector protocol, with pinned sources and an invitation to correct it.
sidebar:
  order: 9
  label: LSP
relationship: protocol
peer: LSP
peer_url: https://github.com/microsoft/language-server-protocol
last_verified: 2026-12-05
claim_sources:
  - https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md
  - https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/crates/seikika-model/schema/connector-messages.schema.json
  - https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md
  - https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/metaModel/metaModel.json
---

LSP connects an editor to a long-running language server, so it does not do catalog sync and most catalog rows below do not apply. It is here as the best-known design for a host supervising a tool process. It is ahead of Seikika on that job. It has a machine-readable meta model, partial results and a response to every cancel. Its edits are bound to a document version and their failure handling is negotiated. It has also kept backward compatibility since 3.0. Seikika adds what records need and documents do not: deletion, cursors, priorities and deadlines.

:::note[Tell us where this is wrong]
This page is written to be corrected. Each cell links to the lines it relies on, at a pinned commit. If a cell is wrong, out of date or unfair to LSP or to Seikika, [open a correction](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20LSP) with a primary source, or [edit this page](https://github.com/seikika/seikika/edit/main/npm/site/src/content/docs/compare/protocols/lsp.md). To check the page with a coding agent, use the prompt below. Corrections that show Seikika should change are the most useful kind.
:::

## Fact-check this page with your agent

Copy this prompt into a coding agent that can read GitHub.

```text wrap
Fact-check https://seikika.com/compare/protocols/lsp/ against the primary sources it links, holding claims about LSP and Seikika to the same standard. If anything is wrong or out of date, open a pull request to github.com/seikika/seikika that fixes npm/site/src/content/docs/compare/protocols/lsp.md and cites your evidence.
```

## Versions compared

- LSP 3.18 (current; 3.19 is upcoming with no changes yet) at [`78d0093`](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L734).
- Seikika connector protocol v1 on `main` at [`0907582`](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md). Actions are not yet in a release; the latest is v0.5.0.

Each row is one question a connector author would ask. "Not specified" means we found nothing in the pinned sources, not that no implementation does it.

## Row by row

| Question | LSP | Seikika |
|---|---|---|
| Scope | Language features and edits for documents in an editor, not records. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L420-L426) | Reads and actions on one session: `resync`, `refresh`, `preview` and `run`. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L84-L124) |
| Transport and framing | A `Content-Length` header and a JSON-RPC 2.0 body over stdio, a pipe or a socket. No size limit. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L32-L73) | One JSON object per LF-terminated line on stdio, 8 MiB per frame. The same messages over authenticated HTTP. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L13-L19), [HTTP](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L139) |
| Who drives | Both sides send requests. The client pushes document state; the server pushes diagnostics and can ask for edits. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L496) | The host sends commands to a long-running process. The connector can `open` a command of its own for an event. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L84-L94), [`open`](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L73) |
| Versions and unknown fields | `initialize` exchanges capabilities once; no protocol version check. Unknown capabilities should be ignored. [Initialize](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/general/initialize.md?plain=1#L1-L10), [unknown](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/general/initialize.md?plain=1#L357) | `register` lists capabilities and `welcome` lists features. A connector ignores what it does not know; the host rejects unknown keys except `x_` ones. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L9), [negotiation](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L59-L80) |
| Full read and deletions | Not applicable. Pushed diagnostics replace the previous set. [Diagnostics](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/language/publishDiagnostics.md?plain=1#L5-L10) | `snapshot_complete` per kind. The host deletes what a completed scan omitted. An explicit `delete` also exists. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L89), [snapshots](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L100) |
| Incremental read and state | Pull diagnostics: the client sends previous result ids and the server answers `full` or `unchanged`. [Pull diagnostics](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/language/pullDiagnostics.md?plain=1#L339-L394) | The connector sends `state {cursor}`. The host keeps it once the command succeeds and returns it as `since`. It lives in memory, so a portal restart forgets it. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L93), [restart](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L82) |
| Read one object on demand | Every request names a document or position. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L399-L414) | `refresh` one kind by `external_ids`, `selector` or `since`. Each requested id gets a `record` or `not_found`. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L90) |
| Priorities, concurrency, rate limits | None. Servers may answer out of order if correctness holds. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L428-L432) | Four priorities, `max_concurrency`, and `rate_limit`: while it is used up, only interactive work is sent. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L88), [schema](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/crates/seikika-model/schema/connector-messages.schema.json#L113) |
| Deadlines and cancellation | No deadlines. `$/cancelRequest` from either side; the cancelled request still gets a response, possibly partial. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L344-L361) | Commands carry an RFC 3339 `deadline`. `cancel` names its target. An overdue supervised process is restarted. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L94), [deadlines](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L98) |
| Delivery and retries | A reliable stream, no redelivery. After a crash the client restarts the server and resends. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L705-L713) | Reads are delivered at least once, three times at most. Numbered HTTP batches apply once, in order. An action run is delivered once unless it is marked `idempotent`. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L98), [batches](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L78), [runs](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L122) |
| Errors and one invalid record | JSON-RPC errors plus LSP codes. Partial results are discarded after an error, except on cancel. [Partial results](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/types/partialResults.md?plain=1#L28-L33) | `complete` carries a status and typed errors. An invalid record is quarantined, the rest of its batch kept and the command marked `partial`. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L128-L137) |
| Message and record schemas | TypeScript definitions and a machine-readable meta model, from which SDKs are generated. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L724-L730), [meta model](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/metaModel/metaModel.json) | A closed JSON Schema for every message. Record kinds and fields are declared in the portal manifest. [Schema](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/crates/seikika-model/schema/connector-messages.schema.json), [spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L92) |
| Writes: preview, apply, verify | The server proposes a `WorkspaceEdit`, the client applies it against a document version, transactionally if negotiated. [WorkspaceEdit](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/types/workspaceEdit.md?plain=1#L158-L193), [applyEdit](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/workspace/applyEdit.md?plain=1#L56-L82) | `preview` returns effects and an opaque `plan`, which the confirm token covers and `run` carries back. An effect nobody confirmed fails the run. The host verifies by refreshing and checking a postcondition. A long run names a record to follow. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L104-L124), [design](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/docs/design/action-runs.md?plain=1#L163-L166) |
| Credentials | Not specified: the server is a local process. | Never on the wire. Config arrives at launch, and `identity` holds only `{mode, principal}`. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L122), [errors](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L137) |
| Remote deployment | Not specified beyond sockets and pipes. The server exits when the client process dies. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L715-L722) | A remote connector posts batches and long-polls for commands, so it needs no inbound port. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L139), [redelivery](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L91) |
| Conformance tooling | No official conformance suite found; the Node implementation is the reference. [Spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L20) | `seikika connector test` runs the protocol checks. The same kit runs in the browser through WebAssembly. [Spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L124), [kit](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/crates/seikika-connect-core/src/conformance.rs), [workbench](/connector-sandbox/) |
| Ecosystem | About 345 listed servers, 31 SDKs and 70 editors and tools (self-reported). [Servers](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_implementors/servers.md?plain=1#L12-L359) | Young: nine first-party connector crates. SDKs in Rust (reads and actions) and Node, Python and Go (reads). [Crates](https://github.com/seikika/seikika/tree/0907582c5f124daa2ad2843f35b4c90e246d88a0/crates), [spec](https://github.com/seikika/seikika/blob/0907582c5f124daa2ad2843f35b4c90e246d88a0/extensions/connectors/v1.md#L124) |

## Where LSP is stronger

- **Adoption and compatibility.** Hundreds of servers and dozens of clients, compatible since 3.0 through capability flags ([spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L30)).
- **A machine-readable meta model** that SDKs are generated from ([spec](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/specification.md?plain=1#L724-L730)). Seikika has a JSON Schema per message but no meta model to generate SDKs from.
- **Partial results, and a response to every cancel** ([partial results](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/types/partialResults.md?plain=1#L28-L33)). A Seikika connector that cannot interrupt work simply finishes it.
- **Apply semantics.** Edits name a document version, and transactional, abort or undo handling is negotiated ([WorkspaceEdit](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_specifications/lsp/3.18/types/workspaceEdit.md?plain=1#L158-L193)).
- **Dynamic registration** of capabilities after start-up ([register](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_includes/messages/3.18/registerCapability.md?plain=1#L3-L5)).

## Where Seikika differs, and what it costs

- **Records, not documents.** Seikika syncs typed records with deletion and cursors. LSP's lessons transfer to session mechanics, not to data.
- **Line framing.** LF-terminated lines with an 8 MiB cap, where LSP uses `Content-Length` with no cap. *Cost:* a record larger than the cap fails its command.
- **No shutdown handshake or partial-result stream.** Seikika ends a session with EOF and has no `shutdown`/`exit` pair ([shutdown](https://github.com/microsoft/language-server-protocol/blob/78d0093f452920febabb3d50b89c00ce693f8c48/_includes/messages/3.18/shutdown.md?plain=1#L1-L5)). It does have deadlines and priorities, which LSP lacks.

## When to keep LSP

Use LSP whenever a tool serves an editor. It was not designed to feed a catalog, and Seikika is not designed to serve an editor.

## Try both on the same input

We have not run this evaluation; it is a proposal, and the results would replace claims above. Wrap one linter as a language server and as a Seikika connector. Push the same 1,000-file repository through each: workspace pull diagnostics against a resync. Change one file and measure what each sends again. Cancel mid-run and check whether partial output survives. Kill each process and compare how each recovers and what is lost.

## Questions we could not settle

If you know the answer, [tell us](https://github.com/seikika/seikika/issues/new?template=protocol-comparison.md&title=Protocol%20comparison%3A%20LSP).

- Is there an official or de facto conformance suite for LSP?
- Does any 3.19 draft add deadlines or priorities?
- How are diagnostics for a document deleted from the workspace cleared under pull diagnostics?
- How many of the listed servers are maintained?
