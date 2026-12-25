# A portal over Backstage catalog files

This portal is the finished state of [Build a portal from Backstage catalog files](https://seikika.com/next/operators/catalog-files/).
It reads `catalog-info.yaml` files with the [Git files connector](../../crates/seikika-connector-git-files/README.md),
maps them with the [Backstage package](../../packages/backstage/README.md), and needs no Backstage. The [compatibility design](../../docs/design/backstage-compatibility.md)
explains which repositories may define groups, and why.

| File | Holds |
| --- | --- |
| [`seikika.yaml`](seikika.yaml) | The connector and the relationships for permissions |
| [`repos/`](repos/) | Three small repositories. `org` defines the groups and users. `web` tries to add a member to a group, which has no effect |
| [`authz/`](authz/) | A small access model, and tests of who may read what |
| [`fixtures/`](fixtures/) | The records the connector read from `repos/`, for the tests |

With the CLI, the connectors and `SEIKIKA_OPENFGA_BIN` in place, run from this directory:

```sh
seikika test .
seikika serve .
```

The test reports 3 catalog checks and 3 permission tests passing. `seikika serve` then answers on
`http://127.0.0.1:8080` for whoever calls it from your machine. The guide shows how to share it with
tokens and Postgres.

After you change `repos/`, write the fixtures again:

```sh
seikika connector records --portal . --name catalog > fixtures/catalog.ndjson
seikika derive --out /tmp/derived . && cp /tmp/derived/authz/tuples.expected.json authz/
```
