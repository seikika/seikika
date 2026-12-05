---
title: Connector stdio protocol v1
description: Look up registration, scans, targeted reads, actions, completion, and failure handling for a connector written in any language.
---

A stdio connector is a child process that reads commands from standard input and writes replies to standard output. Use this reference when implementing a connector without an SDK or interpreting a failed host check. [Build your first stdio connector](/authors/connector-quickstart/)

To watch the protocol run before you write one, open the [connector workbench](/connector-sandbox/). It runs JavaScript connectors in your browser against the host rules from the current source, which are newer than the release pinned below, and its [protocol tour](/connector-sandbox/tour/) shows one rule per chapter.

To see how this protocol compares with Airbyte, Singer, Port Ocean, Backstage, Crossplane, Terraform, MCP and LSP, and to tell us where it falls short, read [Connector protocols compared](/compare/protocols/).

## Compatibility

The v1 conversation below works with the released v0.2.1 CLI. The Python, Node, and Go SDKs used here come from source revision `b7c955d`. Pin both the CLI release and the SDK revision when distributing a connector. The SDK's implementation version, the CLI version, and the wire major are independent. [CLI release](https://github.com/seikika/seikika/releases/tag/v0.2.1) · [SDK source and test suite](https://github.com/seikika/seikika/tree/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors)

| Input at launch | What the connector does |
| --- | --- |
| `SEIKIKA_CONNECTOR_CONFIG` | Read the JSON object with the connector's resolved configuration. Keep credentials out of diagnostics. |
| `SEIKIKA_CONNECTOR_PROTOCOL` | Accept `v1` or an absent variable (v0.2.1). Reject any other value before registering. |
| stdin and stdout | Read and write one UTF-8 JSON object per line, terminated with LF. Flush each reply. Send human-readable diagnostics to stderr. |

The SDKs limit frames to 8 MiB before LF. The pinned source host also enforces this limit and restarts supervised connectors that exceed a command deadline plus its grace period. For production sizing and recovery, qualify the actual host build you will run. [Wire limits and host behavior](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/v1.md#frames-and-limits) · [Host qualification checks](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/operations.md)

## Registration and a full scan

The connector writes its registration first. Here it advertises a full scan and lookup by external ID for one record kind. `version` identifies the connector you built. `instance` identifies this running copy.

```json
{"type":"register","connector":"example","version":"0.1.0","instance":"example-42","capabilities":{"resync":["example-item"],"refresh":{"example-item":["external_ids"]},"max_concurrency":1}}
```

The host requests a full scan on stdin.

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

## Targeted reads and failures

| Situation | What to send |
| --- | --- |
| A `refresh` requests `external_ids` | Acknowledge it. Send a `record` or a `not_found` for each distinct requested ID. Complete the command. A targeted read leaves unrelated records alone. |
| Upstream confirms a requested ID is absent | Send `not_found` with the command ID, kind, and `externalId`. |
| Upstream times out or returns a service error | Complete with status `failed` and an error object, for example `{"code":"upstream","message":"Inventory returned HTTP 503"}`. |
| The host cancels work or its deadline passes | Bound upstream I/O. A connector that interrupts a command can complete it as `cancelled`. The serial SDKs check deadlines between callbacks and process pending input after the current callback returns. |

For every field, status, supported scope, and deadline rule, use the schema and specification for your host. Implementing a remote HTTP connector also requires authentication and command polling. [v0.2.1 message schema](https://github.com/seikika/seikika/blob/v0.2.1/crates/seikika-model/schema/connector-messages.schema.json) · [Pinned v1 wire specification and refresh transcript](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/v1.md) · [Remote transport](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/docs/design/connector-control.md)

## Actions

Actions on the connector protocol are in the source on `main` after v0.6.0 and are not in a release yet. In v0.6.0 and earlier, actions use a separate executor protocol, which `main` removes. A connector that reads a system can also change it, so one process holds the credentials, the concurrency limit and the rate-limit budget. [Decision](https://github.com/seikika/seikika/blob/main/docs/decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md)

List each action in `register`. `preview: true` says the connector can describe a change before making it; `cancel: true` says it can stop a run. The portal's action names the connector with `executor: {type: connector, connector: example}`.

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
| The run would do more than `confirmed_effects` | Do not do it. Complete `failed`. An effect you report that was not confirmed fails the run anyway. |
| The same `run_id` arrives again | Treat it as the same run, not a second one. |
| The work carries on after you complete, such as a deployment or CI build | Complete with `tracks: {kind, externalId}`, a record you can refresh whose `data.state` becomes `succeeded`, `failed` or `cancelled`. The host keeps the run open and refreshes that record. |
| A preview or run names an action you do not list | Complete `failed` with code `invalid`. |
| The session ends during a run | Nothing to send. The host fails the run with its effect unknown, unless the action is marked `idempotent`. |

`identity` names who asked, never a credential. To act as that user, keep their token in your connector's own store. The host checks a run by refreshing what the action's `expect.refresh` names, so advertise those refresh scopes. To watch a connector that reads and acts, open the Acting card in the [connector workbench](/connector-sandbox/). [Action wire reference](https://github.com/seikika/seikika/blob/main/extensions/connectors/v1.md#actions) · [Golden conversation](https://github.com/seikika/seikika/blob/main/examples/reference-portal/protocol/install-approved-app.ndjson)
