# seikika-serve

[Deploy a portal](https://seikika.com/operators/deploy/).

Runs a portal. It holds what `seikika serve`, `seikika push` and `seikika token create` do, and
links what a running portal needs. The standards tooling is in `seikika-cli`, which depends on it.

This Rust crate is part of the Seikika framework. Use it when maintaining Seikika's
internals.

## Where to start

`server::serve` starts a portal. `manifest::manifest_from` gives the typed manifest that every
command works with.

- [What belongs in the core](https://seikika.com/maintainers/architecture/)
- [Build and check Seikika](https://seikika.com/start/run/)
