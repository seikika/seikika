# seikika-connector-singer

[Read records from a Singer tap](https://seikika.com/connectors/singer/).

Keep using your existing [Singer](https://github.com/singer-io/getting-started) tap. The connector runs it as a subprocess and translates its output into Seikika messages. The tap handles extraction. The adapter checks the record stream before Seikika accepts a complete snapshot. See [connector adapters](../../docs/design/connector-adapters.md) A tool in the box: the standard slot for Singer output, as SARIF is for findings. It runs an
unmodified [Singer](https://github.com/singer-io/getting-started) tap as a subprocess and
translates what the tap prints into Seikika connector messages. Extraction stays the tap's; the
adapter keeps Seikika's guarantees whatever the tap prints. The design is
[connector-adapters.md](../../docs/design/connector-adapters.md) §3.3.

It only reads. It never declares `actions` or an `external_ids` refresh, so an action whose
verification needs a lookup by id needs a first-party connector (§3.6).

## Configure

The portal passes `SEIKIKA_CONNECTOR_CONFIG`:

```json
{
  "name": "shop",
  "source": {"command": ["/opt/taps/tap-shop/bin/tap-shop"], "version": "1.4.0"},
  "sourceConfig": {"api_url": "https://shop.example.com", "token": "${secret:shop-token}"},
  "streams": {
    "orders": {"kind": "order", "replicationKey": "updated_at"},
    "order_lines": {"kind": "order-line", "key": ["order_id", "sku"]}
  }
}
```

| Key | Meaning |
|---|---|
| `name` | The connector's name in the manifest (default `singer`); the prefix of every external id |
| `source.command` | The tap's argv, run without a shell. The adapter appends `--config`, `--catalog` and `--state` with paths to private temp files |
| `source.catalog` | Optional catalog file; without it the tap runs with `--discover` at start-up |
| `source.version` | Optional pinned version, logged at start-up |
| `sourceConfig` | The tap's config file. The adapter adds `emit_activate_version_messages: true`, and redacts every string value of six or more characters from the tap's stderr and its own errors and logs |
| `streams` | Tap stream id → `{kind, key?, replicationKey?}`; each mapped stream emits records of that kind, one stream per kind |

Start-up refuses a configured stream the catalog lacks, a stream with no key from config or
catalog, and a kind mapped from two streams.

## What it emits

| Singer | Seikika |
|---|---|
| `RECORD` | `record` of the stream's kind, id `<name>:<stream>/<k1>/<k2>…` (key values as canonical JSON, `/` and `%` percent-encoded), `observed_at` from `time_extracted` |
| `RECORD` with `_sdc_deleted_at` | `delete` |
| `RECORD` before its `SCHEMA`, or missing a key property | quarantined: an `invalid_message` error, and the command ends `partial` |
| `ACTIVATE_VERSION` | `snapshot_complete` in a resync, only when every record of the stream carried that version, nothing was quarantined, the adapter sent no signal and the tap exited 0 |
| `STATE` | per kind, the stream's bookmark as the `since` cursor; and the merged bookmarks as the connector-wide state. Kept only from a clean exit, never past a quarantined record |
| `BATCH`, unknown types, malformed lines | errors, never dropped silently; a line that names no stream drops every cursor of the run |

Capabilities are `resync` for every mapped kind and `refresh … since` where the catalog lists a
valid replication key and does not force `FULL_TABLE`. On cancel or deadline the tap's process
group gets SIGTERM, then SIGKILL after five seconds; a run the adapter signalled keeps no cursor
even if the tap writes state and exits 0, as Singer SDK taps do.

## Test

`cargo test -p seikika-connector-singer` runs without network, Python or third-party taps:

- golden transcripts in `tests/fixtures/golden/` (set `SEIKIKA_BLESS=1` to rewrite them after
  review) and property tests of the translator;
- the conformance kit against the built binary with a replay tap (`tests/conformance.rs`);
- fault injection with `tests/fixtures/taps/fault-tap.sh` (`tests/faults.rs`): non-zero exits,
  signals, SIGTERM handlers that write state, malformed lines, a tap that ignores SIGTERM, and a
  canary secret that must not reach stdout or stderr.

Run the conformance kit on a configured tap with
`seikika connector test --name <name> --portal <dir> -- seikika-connector-singer`.
