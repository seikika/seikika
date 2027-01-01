# Three Backstage deployments, one portal

When Acme acquired Globex and Initech, all three companies kept their Backstage deployments. How can Acme apply the same standards to every component?

Give [`seikika-connector-backstage`](../../crates/seikika-connector-backstage/README.md) one entry per deployment. The [backstage package](../../packages/backstage/README.md) maps the records into a shared catalog so you can score the components together. [Backstage compatibility](../../docs/design/backstage-compatibility.md)

| File | Holds |
| --- | --- |
| [`seikika.yaml`](seikika.yaml) | The three entries in precedence order (Acme first), the reviewed aliases, the `group-catalog` scorecard and the `backstage` surface |
| [`backstage/`](backstage/) | What a real `@backstage/plugin-catalog-backend` 4.0.6 served for each company's catalog |
| [`fixtures/`](fixtures/) | What the connector read from those catalogs, for `--fixtures` |

```sh
seikika report examples/backstage-federation --fixtures
scripts/backstage-acceptance.sh   # live, against three stand-in Backstages
```

What it shows:

- **One catalog.** Each deployment's components, APIs, systems and teams are entities, with
  ids that say which deployment they came from: `component:globex/ledger`.
- **Merges you review.** Globex catalogued Acme's design system as `shared-ui`; Initech
  catalogued Acme's identity API as a stub of its own. Two lines in `aliases` merge them, and
  Initech's `tps-reports` then consumes `api:acme/identity`.
- **People across companies.** Jun Park is `jun` at Acme and `jpark` at Globex, with one email:
  one user, a member of both payments teams.
- **One standard.** `group-catalog` scores Acme's and the acquisitions' components alike: three
  reach silver, three stop at bronze, among them Initech's deprecated `tps-reports`.
- **Outages stay local.** With Globex down, `seikika report` fails naming it, and
  `--skip globex` reports the other two.
- **Backstage reads it back.** `seikika serve` answers Backstage's Catalog REST API over the
  merged catalog at `/x/backstage/api/catalog`, through the
  [backstage surface](../../crates/seikika-surface-backstage/README.md), as each signed-in
  caller. `SEIKIKA_CONNECTORS=off seikika serve examples/backstage-federation --fixtures` serves
  it without any Backstage.

To read your own deployments, set `url`, the token secret and `uiUrl` for each entry. A token
needs only to read the catalog, such as a static `backend.auth.externalAccess` token restricted
to it.
