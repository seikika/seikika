# Connector scaffold

Minimal stdio connector for the **package author** SDLC
([connector-control.md](../../docs/design/connector-control.md),
decision [D01M83FFM2K6XS4EAVHVP92TBDZ](../../docs/decisions/D01M83FFM2K6XS4EAVHVP92TBDZ.md)).
Copy this directory and rename the crate. It depends on the released
`seikika-connect` from crates.io, so a copy builds unchanged. To build against
this checkout's source instead, uncomment the `[patch.crates-io]` block in
`Cargo.toml`.

## Check

```bash
cargo build
seikika connector test --name example --portal portal -- target/debug/example-connector
mkdir -p OUT
seikika connector drive --kinds example-item --format catalog --out OUT/entities.ndjson \
  --config '{"seed":"alpha"}' \
  -- target/debug/example-connector
```

Both commands must exit 0. `--format catalog` writes `{kind,id,data}` NDJSON
(decision [D01M83GQ1KP8A0WR3P2S7AG54WQ](../../docs/decisions/D01M83GQ1KP8A0WR3P2S7AG54WQ.md)).
Follow the [connector guide](../../docs/design/connector-adapters.md) and check `seikika connector test --help`.
