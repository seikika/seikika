# seikika-connect-core

[Check a connector’s scan and lookup messages](https://seikika.com/reference/connector-protocol/).

Holds the rules of Seikika's connector control channel without any I/O: the command hub
(coalescing, delivery leases and redelivery, concurrency and rate limits, deadlines and
cancel), the stdio session handshake and batching, message validation with fix hints,
quarantine of invalid results, snapshot reconciliation, restart backoff, the conformance kit
and a seeded simulation.

This Rust crate is part of the Seikika framework: the box that carries the protocol. It reads no
clock and opens no pipe, so `seikika serve` (through `seikika-connect`) and the browser connector
sandbox (through `seikika-connect-wasm`) run the same code.

## Where to start

- `hub::HubCore` for what happens to a command between request and completion.
- `conformance::Kit` for the checks `seikika connector test` runs.
- `sim::run` for a portal, a connector and a faulty upstream under one seed.

```sh
cargo test -p seikika-connect-core
```

- [Connector control design](https://github.com/seikika/seikika/blob/main/docs/design/connector-control.md)
- [Connector sandbox](https://seikika.com/connector-sandbox/)
