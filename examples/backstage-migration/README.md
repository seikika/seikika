# One Backstage deployment, taken over by a Seikika portal

This portal is the finished state of [Move from Backstage to Seikika](https://seikika.com/operators/migrate-from-backstage/).
It reads one Backstage through the [Backstage connector](../../crates/seikika-connector-backstage/README.md),
keeps every reference in Backstage's `default` namespace, gives one annotation a field of its own,
and serves the catalog back through Backstage's own API, under Backstage's references. An OpenFGA model replaces
the permission policy.

| File | Holds |
| --- | --- |
| [`seikika.yaml`](seikika.yaml) | The connector, the extra field, the surface and the relationships for permissions |
| [`authz/model.fga`](authz/model.fga) | Who reads what. Everyone reads the catalog, and only owners and administrators read resources |
| [`authz/model.fga.yaml`](authz/model.fga.yaml) | Tests of that policy, including membership of a parent group |
| [`fixtures/`](fixtures/) | 52 records the connector read from a Backstage 1.58.0 app that served Backstage's sample catalog. Long API definitions are shortened |

The [compatibility design](../../docs/design/backstage-compatibility.md) says why the importer reads a
running Backstage and what the Backstage-compatible API promises.

From the Seikika checkout, with the CLI installed and `SEIKIKA_OPENFGA_BIN` set to an OpenFGA server:

```sh
seikika validate examples/backstage-migration
seikika test examples/backstage-migration
```

The last lines report 4 catalog checks and 12 permission checks passing. To read a real Backstage,
set `BACKSTAGE_URL`, `BACKSTAGE_UI_URL` and `SEIKIKA_SECRET_BACKSTAGE_TOKEN`, replace the groups
with your own, and run `seikika serve examples/backstage-migration`.

The sample catalog comes from [backstage/backstage](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f/packages/catalog-model/examples),
copyright The Backstage Authors, under the Apache License 2.0.
