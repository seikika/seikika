---
title: Connector stdio protocol v1
description: Look up registration, scans, targeted reads, actions, completion, and failure handling for a connector written in any language.
---

A stdio connector runs as a child process. It reads commands from standard input and writes replies to standard output. Compare those messages with the examples here when a host check fails or you’re implementing the protocol yourself.

[Build your first stdio connector](/authors/connector-quickstart/)

To watch the protocol run before you write one, open the [connector workbench](/connector-sandbox/). It runs JavaScript connectors in your browser against the host rules from the current source on `main`, which can be newer than your CLI. Its [protocol tour](/connector-sandbox/tour/) shows one rule per chapter.

To see how this protocol compares with Airbyte, Singer, Port Ocean, Backstage, Crossplane, Terraform, MCP and LSP, and to tell us where it falls short, read [Connector protocols compared](/compare/protocols/).

## Compatibility

This page describes the v1 protocol as the Seikika 0.22.0 CLI and the Python, Node, and Go SDKs in the 0.22.0 source implement it. When you distribute a connector, state the CLI release you tested against. The SDK's implementation version, the CLI version, and the wire major version change independently. [0.22.0 source](https://github.com/seikika/seikika/tree/v0.22.0) · [SDK source and test suite](https://github.com/seikika/seikika/tree/v0.22.0/extensions/connectors)

| Input at launch | What the connector does |
| --- | --- |
| `SEIKIKA_CONNECTOR_CONFIG` | Read the JSON object with the connector's resolved configuration. Keep credentials out of diagnostics. |
| `SEIKIKA_CONNECTOR_PROTOCOL` | Accept `v1`, or an absent variable, which means v1 for older hosts. Exit before registering on any other value. |
| stdin and stdout | Read and write one UTF-8 JSON object per line, terminated with LF. Flush each reply. Send human-readable diagnostics to stderr. |

The SDKs limit frames to 8 MiB before LF. The 0.22.0 host enforces the same limit. It restarts a supervised connector that runs past a command deadline plus its grace period.

From 0.20, the Rust SDK skips oversized records and logs a warning. The host replaces NUL characters with U+FFFD and quarantines a record whose `externalId` is longer than 2,000 bytes.

A remote connector sends a batch of up to 8 MiB, where earlier hosts accept 2 MiB, and the Rust SDK sends a larger result in several requests. For production sizing and recovery, qualify the host build you will run. [Wire limits and host behavior](https://github.com/seikika/seikika/blob/v0.22.0/extensions/connectors/v1.md#frames-and-limits) · [Host qualification checks](https://github.com/seikika/seikika/blob/v0.22.0/extensions/connectors/operations.md)

## Registration and a full scan

The connector writes its registration first. Here it advertises a full scan and lookup by external ID for one record kind. `version` identifies the connector you built. `instance` identifies this running copy.

```json
{"type":"register","connector":"example","version":"0.1.0","instance":"example-42","capabilities":{"resync":["example-item"],"refresh":{"example-item":["external_ids"]},"max_concurrency":1}}
```

The host can first send a `welcome` message that lists the features it supports. Ignore every message whose `type` is not `command`. Then the host requests a full scan on stdin.

```json
{"type":"command","command_id":"cmd_1","command":"resync","kinds":["example-item"]}
```

The connector writes four lines to stdout. Echo the host's `command_id` exactly on every reply to that command.

```jsonl
{"type":"ack","command_id":"cmd_1"}
{"type":"record","command_id":"cmd_1","kind":"example-item","externalId":"example:alpha","data":{"id":"alpha","title":"Example alpha"}}
{"type":"snapshot_complete","command_id":"cmd_1","kind":"example-item"}
{"type":"complete","command_id":"cmd_1","status":"succeeded"}
```

Send one `snapshot_complete` for each kind you finished scanning. This allows the host to remove previously seen records that the scan omitted. An empty successful scan also needs its marker. If an upstream page fails, leave that kind open and complete the command with an error. Records already sent can be visible.

## What every reader must handle

- Skip a message whose `type` you do not know, and ignore fields you do not know.
- Skip a line that is not valid JSON and keep reading.
- If a command's `deadline` has passed, do not read the source. Complete it as `cancelled` with the error code `deadline_exceeded`.
- Start every `externalId` with lowercase letters, digits or hyphens and a colon, such as `example:alpha`. The host refuses any other form.

`seikika connector test` checks each of these.

## Targeted reads and failures

This transcript asks for two records, one of which no longer exists. The first line comes from the host.

```jsonl
{"type":"command","command_id":"cmd_2","command":"refresh","kind":"example-item","external_ids":["example:alpha","example:gone"],"priority":"interactive","deadline":"2099-01-01T00:00:00Z"}
{"type":"ack","command_id":"cmd_2"}
{"type":"record","command_id":"cmd_2","kind":"example-item","externalId":"example:alpha","data":{"id":"alpha","title":"Example alpha"}}
{"type":"not_found","command_id":"cmd_2","kind":"example-item","externalId":"example:gone"}
{"type":"complete","command_id":"cmd_2","status":"succeeded"}
```

A `not_found` does not remove the entity from the catalog. A completed full scan that omits the record does, and so does a `delete` message:

```json
{"type":"delete","command_id":"cmd_1","kind":"example-item","externalId":"example:gone"}
```

If a scan omits 90% or more of a kind's records, and the kind had more than one, the portal keeps them and logs `held resync deletes`. Send a `delete` for each record that no longer exists. The portal does not hold those. In the Next edition, an administrator can also [accept the removal](/operators/observability/#fix-a-connector-that-fails-or-falls-behind).

To leave out an item that is wrong, do not send it, and say why with a `log` message. Administrators see the latest warnings of each connector in **Operations**:

```json
{"type":"log","level":"warn","message":"payments/dataset.yaml: restricted data needs retentionDays"}
```

| Situation | What to send |
| --- | --- |
| A `refresh` requests `external_ids` | Acknowledge it. Send a `record` or a `not_found` for each distinct requested ID. Complete the command. In the Next edition, `succeeded` becomes `partial` if a requested ID got no answer, and `failed` if none did. A `delete` is an answer too. A targeted read leaves unrelated records alone. |
| Upstream confirms a requested ID is absent | Send `not_found` with the command ID, kind, and `externalId`. |
| Upstream times out or returns a service error | Complete with status `failed` and a list of errors, for example `"errors":[{"code":"upstream","message":"Inventory returned HTTP 503"}]`. |
| The host cancels work or its deadline passes | Bound upstream I/O. A connector that interrupts a command can complete it as `cancelled`. The serial SDKs check deadlines between callbacks and process pending input after the current callback returns. |

For every field, status, supported scope, and deadline rule, use the schema and specification for your host. Implementing a remote HTTP connector also requires authentication and command polling. [0.22.0 message schema](https://github.com/seikika/seikika/blob/v0.22.0/crates/seikika-model/schema/connector-messages.schema.json) · [v1 wire specification and refresh transcript](https://github.com/seikika/seikika/blob/v0.22.0/extensions/connectors/v1.md) · [Remote transport](https://github.com/seikika/seikika/blob/v0.22.0/docs/design/connector-control.md)

## Actions

Since 0.7, a connector that reads a system can also change it through actions. One process then holds the credentials, the concurrency limit, and the rate-limit budget for that system. Releases up to 0.6 ran actions through a separate executor protocol, which 0.7 removes. The Rust SDK supports actions. The Python, Node, and Go SDKs read records only. [Design decision](https://github.com/seikika/seikika/blob/v0.22.0/docs/decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md)

List each action in `register`. Set `preview: true` if the connector can describe a change before making it, and `cancel: true` if it can stop a run. Declare `capabilities.actions` only for hosts at 0.7 or later. In the portal manifest, the action selects the connector with `executor: {type: connector, connector: example}`.

```json
{"type":"register","connector":"example","version":"0.2.0","instance":"example-42","capabilities":{"resync":["example-item"],"refresh":{"example-item":["external_ids"]},"actions":{"retier":{"preview":true}},"max_concurrency":1}}
```

After the host's `welcome` lists the `actions` feature, it can ask for a preview. Make no change. Reply with the effects, and optionally a `plan` that the host returns unchanged with the run. A preview reports no records.

```jsonl
{"type":"command","command_id":"cmd_2","command":"preview","reason":"preview retier","priority":"interactive","deadline":"2026-12-05T12:00:30Z","action":"retier","action_version":"sha256:5e1c","entity":{"id":"example:alpha"},"inputs":{"tier":1},"identity":{"mode":"user","principal":"user:ana"}}
{"type":"ack","command_id":"cmd_2"}
{"type":"complete","command_id":"cmd_2","status":"succeeded","effects":[{"resource":"example:alpha","operation":"update","before":{"tier":2},"after":{"tier":1}}],"plan":{"from":2}}
```

Once a person or agent confirms that preview, the host sends the run with the confirmed effects and the plan. Report the records you changed and complete with the effects you made.

```jsonl
{"type":"command","command_id":"cmd_3","command":"run","reason":"run_7Hq2: retier","priority":"interactive","deadline":"2026-12-05T12:10:00Z","action":"retier","action_version":"sha256:5e1c","entity":{"id":"example:alpha"},"inputs":{"tier":1},"identity":{"mode":"user","principal":"user:ana"},"run_id":"run_7Hq2","confirmed_effects":[{"resource":"example:alpha","operation":"update"}],"plan":{"from":2}}
{"type":"ack","command_id":"cmd_3"}
{"type":"record","command_id":"cmd_3","kind":"example-item","externalId":"example:alpha","data":{"id":"alpha","title":"Example alpha","tier":1}}
{"type":"complete","command_id":"cmd_3","status":"succeeded","effects":[{"resource":"example:alpha","operation":"update"}],"outputs":{"tier":1}}
```

| Situation | What to send |
| --- | --- |
| The run would do more than `confirmed_effects` | Make no change. Complete with status `failed`. An effect you report that was not confirmed fails the run anyway. |
| The same `run_id` arrives again | Treat it as the same run. Do not repeat the change. |
| The work carries on after you complete, such as a deployment or CI build | Complete with `tracks: {kind, externalId}`, a record you can refresh whose `data.state` becomes `succeeded`, `failed` or `cancelled`. The host keeps the run open and refreshes that record. |
| A preview or run names an action you do not list | Complete with status `failed` and error code `invalid`. |
| The session ends during a run | You have nothing to send. The host fails the run with its effect unknown, unless the action is marked `idempotent`. |

`identity` identifies who asked and never carries a credential. To act as that user, keep their token in your connector's own store. The host verifies a run by refreshing the records listed in the action's `expect.refresh`, so advertise those refresh scopes. To watch a connector that reads and acts, open the Acting card in the [connector workbench](/connector-sandbox/). [Action wire reference](https://github.com/seikika/seikika/blob/v0.22.0/extensions/connectors/v1.md#actions) · [Golden conversation](https://github.com/seikika/seikika/blob/v0.22.0/examples/reference-portal/protocol/install-approved-app.ndjson)
