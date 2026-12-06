# seikika-org-wasm

Compiles the organization scenario harness to WebAssembly for the federation playground. The
module has a four-function ABI and one import, `env.seikika_random`, and needs no JavaScript glue.

This Rust crate is part of the Seikika framework. Use it when maintaining the playground's
engine.

## Where to start

Build it from the repository root with the target the docs site uses:

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked -p seikika-org-wasm --target wasm32-unknown-unknown --profile wasm
node npm/site/scripts/federation-data.mjs   # builds it, then evaluates every scenario with it
```

- [Federation playground](https://seikika.com/federation/playground/)
- [Enterprise federation design](https://github.com/seikika/seikika/blob/main/docs/design/enterprise-federation.md)
