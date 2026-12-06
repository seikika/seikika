# seikika-org

Runs organization scenarios: builds every portal an organization runs from one scenario file,
validates and derives each with the real pipeline, composes each parent's federated view, and
checks the scenario's own assertions. It also writes a scenario's tree out as an ordinary
checkout for the `seikika` CLI.

This Rust crate is part of the Seikika framework. Use it when adding or changing an
organization scenario, or when maintaining federation's kind extensions and vocabulary checks.

## Where to start

Each file in `examples/enterprise-federation/orgs/` is a scenario. Run them all, with their
golden summaries, from the repository root:

```sh
cargo test -p seikika-org
SEIKIKA_ORG_WRITE=1 cargo test -p seikika-org   # after a reviewed change: rewrite expected/
cargo run -p seikika-org --example org -- examples/enterprise-federation/orgs/acquisition.yaml
```

- [Federation across teams](https://seikika.com/concepts/federation/)
- [Enterprise federation design](https://github.com/seikika/seikika/blob/main/docs/design/enterprise-federation.md)
- [Organization catalog and playground](https://seikika.com/federation/)
