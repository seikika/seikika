# seikika-connect-wasm

Compiles the connector control channel's rules (`seikika-connect-core`) to WebAssembly for the
connector sandbox on the docs site: the workbench, the fault lab and the guided tour. The module
has a four-function ABI (`seikika_alloc`, `seikika_free`, `seikika_call`, `memory`) and one
import, `env.seikika_random`, and needs no JavaScript glue. Each call is one JSON request with an
`op`; the crate docs list them.

This Rust crate is part of the Seikika framework. Use it when maintaining the sandbox's engine.

## Where to start

Build it from the repository root with the target the docs site uses:

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked -p seikika-connect-wasm --target wasm32-unknown-unknown --profile wasm
node npm/site/scripts/connector-sandbox-data.mjs   # builds it and copies it into the site
```

- [Connector sandbox](https://seikika.com/connectors/sandbox/)
- [Connector control design](https://github.com/seikika/seikika/blob/main/docs/design/connector-control.md)
