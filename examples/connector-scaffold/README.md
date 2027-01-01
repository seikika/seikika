# Connector scaffold

To build a stdio connector, copy this directory and rename the crate. Point `seikika-connect` at a released Seikika checkout or use a local path dependency.

See the [control protocol](../../docs/design/connector-control.md) and the [connector authoring guide](../../docs/decisions/D01M83FFM2K6XS4EAVHVP92TBDZ.md) for the decisions behind the scaffold.

## Check

```bash
cargo build
seikika connector test --name example --portal portal -- target/debug/example-connector
mkdir -p OUT
seikika connector drive --kinds example-item --format catalog --out OUT/entities.ndjson \
  --config '{"seed":"alpha"}' \
  -- target/debug/example-connector
```

Both commands should exit 0. With `--format catalog`, look for one `{kind,id,data}` object per line of NDJSON. See the [catalog output format](../../docs/decisions/D01M83GQ1KP8A0WR3P2S7AG54WQ.md) for details.

Follow the [connector guide](../../docs/design/connector-adapters.md) and check `seikika connector test --help`.
