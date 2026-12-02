# Organization scenarios for federation

Sixteen organization structures, each a single YAML file in [`orgs/`](orgs/): teams, the standards
packages they own, the portals they run, the records those portals read, and assertions about
the federated result. They test how Seikika composes many owners' standards: kind extensions,
declared terms, collisions, namespace clashes, version skew and roll-ups. The
[federation catalog](https://seikika.com/federation/) renders each one, and the
[playground](https://seikika.com/federation/playground/) runs them in the browser.

Run every scenario, its assertions and its reviewed summary in [`expected/`](expected/) from the
repository root:

```sh
cargo test -p seikika-org
```

Expect `test every_scenario_holds ... ok`. A failure names the scenario and the assertion. After a
reviewed change to a scenario's behaviour, rewrite its summary and inspect the diff:

```sh
SEIKIKA_ORG_WRITE=1 cargo test -p seikika-org
git diff examples/enterprise-federation/expected/
```

Every structure names a full-stack squad under `squads`. Run any structure with N copies of it;
above one, the result's tests are the invariants that must hold for any number of squads:

```sh
cargo run -p seikika-org --example org -- examples/enterprise-federation/orgs/functional.yaml --squads 64
```

Replay scenarios through the real CLI, with each root written out as a checkout of component
portals, package directories and GitLab-style record fixtures:

```sh
cargo test -p seikika-cli --test org_full_stack
cargo run -p seikika-org --example org -- examples/enterprise-federation/orgs/acquisition.yaml --export /tmp/acquisition enterprise
target/debug/seikika validate /tmp/acquisition/.seikika --tree
```

To add a structure, copy the closest scenario, rename `name` to match the file, write a
`recognize` sentence and its `grouping` tags (the gallery's search and filters use them), name its
full-stack squad under `squads` (a `token` that appears in the squad's ids and nobody else's), and write
assertions for what the structure should show. Every invalid portal must be named in an
assertion. See the [enterprise federation design](../../docs/design/enterprise-federation.md)
for the model and the scenario format.
