# seikika-capabilities

[Decide where a new capability goes](https://seikika.com/maintainers/architecture/).

What a portal shows beside its catalog: documents and search, the panels of other tools, and
Kubernetes workloads. Each implements `seikika_api::capability::Capability`. The server does not
depend on this crate or name anything in it. `seikika-serve` puts them together.

This Rust crate is part of the Seikika framework. Use it when maintaining Seikika's
internals.

## Where to start

`all` gives the capabilities in the order they take their turns. To add one, write a module with a
type that implements `Capability`, and add it there.

- [Build and check Seikika](https://seikika.com/start/run/)
