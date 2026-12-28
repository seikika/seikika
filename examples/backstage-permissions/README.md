# A Backstage permission policy, moved

A portal that keeps one Backstage permission policy's decisions: who reads which entity, who may
refresh or remove it, and who may run a template. The catalog comes from the
[Backstage package](../../packages/backstage/README.md); the policy is an OpenFGA model.

[Move a Backstage permission policy](https://seikika.com/next/operators/backstage-permissions/) is
the guide, with the rules that have no equivalent.

The policy, as Backstage would write it:

| Backstage rule | Here |
|---|---|
| `catalog.entity.read`: allow, unless tagged `restricted` and the reader is not an owner | `component#can_view`, through `open_to` |
| `catalog.entity.read` on a `Resource`: `isEntityOwner` | `resource#can_view` |
| `catalog.entity.refresh` and `catalog.entity.delete`: `isEntityOwner` | `can_refresh`, and the action `retire-component` |
| `scaffolder.task.create`: named people | `system#can_create_component`, and the action `create-component` |
| Allow everything for `group:platform` | `portal#admin` |

| File | What it is |
|---|---|
| [seikika.yaml](seikika.yaml) | The portal: how the catalog becomes relationships, and the two actions |
| [authz/model.fga](authz/model.fga) | The model |
| [authz/model.fga.yaml](authz/model.fga.yaml) | One test for each rule, with someone it allows and someone it refuses |
| [authz/owner-only.fga](authz/owner-only.fga) | The policy Backstage's documentation starts with: owners only, with no exception |
| [authz/tuples.expected.json](authz/tuples.expected.json) | The relationships the portal derives, which the tests use |
| [fixtures/acme.ndjson](fixtures/acme.ndjson) | A made-up catalog of four components |

`Domain` has no type in the model on purpose: it shows that such a kind is visible to everyone who
is signed in.

## Check it

From the repository root, with the CLI built and OpenFGA installed:

```sh
seikika validate examples/backstage-permissions
seikika test examples/backstage-permissions
cargo test -p seikika-serve --test backstage_permissions
```

The last command serves the portal and compares each answer about a hidden entity with the answer
about one that does not exist.

Decision: [hidden entities read as missing](../../docs/decisions/D01MAP487Z3MHQY5PH9FQQFGGWF.md).
