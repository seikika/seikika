---
title: Singer adapter configuration
description: Settings, how Singer messages become records, and likely failures for the Singer adapter.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. They describe the 0.2 source track. [Connector overview](/connectors/singer/) · [Worked example](/connectors/singer/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `name` | `singer` | The connector's name in the manifest, and the prefix of every external ID. Lowercase letters, digits and hyphens. |
| `source.command` | Required | The tap's argv, run without a shell. The adapter adds `--config`, `--catalog` and `--state` with paths to private temporary files, so no credential is on the command line. |
| `source.catalog` | Discovered | A catalog file to use instead of running the tap with `--discover` at start-up. |
| `source.version` | Omitted | The tap's pinned version, logged at start-up. |
| `sourceConfig` | `{}` | The tap's own config file. Put secrets in it as `${secret:…}`. The adapter adds `emit_activate_version_messages: true`, and removes every string value of six or more characters from the tap's stderr and from its own errors and logs. |
| `streams` | Required | Tap stream ID → `{kind, key, replicationKey}`. Each mapped stream sends records of its `kind`, one stream per kind. `key` overrides the catalog's key properties; `replicationKey` picks the bookmark field for incremental reads. |

Start-up fails for a configured stream the catalog lacks, a stream with no key from config or catalog, and a kind mapped from two streams.

## Declare the connector

Declare the kinds the streams map to. The adapter refreshes only by bookmark, never by ID, so declare no `external_ids` refresh, and use a first-party connector for an action whose verification reads one record by ID.

```yaml
connectors:
  - name: inventory
    package: builtin:singer
    runtime: in-image
    config:
      name: inventory
      source: {command: ["/opt/taps/tap-csv/bin/tap-csv"], version: "1.4.0"}
      sourceConfig:
        files:
          - {entity: services, path: /data/services.csv, keys: [id]}
      streams:
        services: {kind: service}
    records: [service]
```

## Record kinds

Every mapped stream becomes records of its configured kind, with the external ID `<name>:<stream>/<key values>`. Key values are canonical JSON, with `/` and `%` percent-encoded, so a service with the string ID `checkout` is `inventory:services/"checkout"`. The record's fields are the tap's record, and its observation time is the tap's `time_extracted`, or the time the adapter read the line if the tap sent none. A key value that is an integer too large to read exactly (beyond 64 bits) is set aside, so two such keys never share an ID.

| Singer message | What the adapter sends |
| --- | --- |
| `RECORD` | A record of the stream's kind |
| `RECORD` with `_sdc_deleted_at` | A delete |
| `RECORD` before its `SCHEMA`, missing a key property, or with a key too large to read exactly | An `invalid_message` error; the command ends `partial` |
| `ACTIVATE_VERSION` | Without a version, an error that keeps the snapshot open. Otherwise `snapshot_complete` in a resync, only when every record of the stream carried that version, nothing was set aside, the adapter sent no signal and the tap exited 0 |
| `STATE` | The stream's bookmark as the kind's `since` cursor, kept only from a clean exit and never past a record that was set aside |
| `BATCH`, an unknown type or a malformed line | An error, never dropped; a line that names no stream drops every cursor of the run |

The adapter registers `resync` for every mapped kind, and `refresh` by `since` where the catalog lists a valid replication key and does not force `FULL_TABLE`. It never declares actions.

## Cancel and failures

On cancel or a deadline the tap's process group gets SIGTERM, then SIGKILL after five seconds. A tap that closes its stdout but does not exit within 30 seconds fails the run, and its group is ended the same way. A run the adapter signalled keeps no cursor, even if the tap writes state and exits 0, as taps built on the Meltano Singer SDK do.

If a resync completes `partial` with `invalid_message` errors, the tap sent records the adapter could not place: check the stream's key properties in the catalog or set `key`. If it fails because the tap exited non-zero, read the tap's stderr, which the adapter passes to its own stderr with config values removed. If a tap rewrites its config file during a run, the run fails.

[Adapter implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-singer/src) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/singer) · [Adapter design](https://github.com/seikika/seikika/blob/main/docs/design/connector-adapters.md)
