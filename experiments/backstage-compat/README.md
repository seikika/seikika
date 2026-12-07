# Radical compatibility with Backstage

Can Seikika be a drop-in for Backstage at the seams Backstage keeps stable, and can federation
be built from connectors instead of beside them? Five proofs of concept, each a script that
starts real Backstage backends from npm and real Seikika binaries, and exits 1 if a claim fails.
The design, the conclusions and what they would change are in
[backstage-compatibility.md](../../docs/design/backstage-compatibility.md) (decision
[D01M96M10XSZJYC4C76G674BR14](../../docs/decisions/D01M96M10XSZJYC4C76G674BR14.md)). This is the
top-down end of the focus: the central portal over deployments it does not own.

## Run

```bash
cargo build                       # target/debug/seikika and the connector binaries
experiments/backstage-compat/run.sh          # every proof; or one of:
experiments/backstage-compat/run.sh churn    # | federation | warehouse | adapters | compat
```

Backstage is installed into `BS_WORK` (default `/tmp/bsc`) at the versions pinned in
[stack.py](./stack.py): `plugin-catalog-backend` 4.0.6, `backend-defaults` 0.19.1,
`catalog-client` 1.16.4, `catalog-model` 1.10.3, `plugin-catalog-node` 3.0.0. Each script writes
its claims and measurements to [results/](./results).

## The proofs

| Script | Question | Result |
|---|---|---|
| [surface_churn.py](./surface_churn.py) | Which Backstage contracts break, counted from each package's published CHANGELOG since 2024-12-01? | Data 0, wire 1, implementation 17, extension APIs 54 breaking entries ([surface-churn.json](./results/surface-churn.json)) |
| [federation_demo.py](./federation_demo.py) | Can one portal unify three companies' Backstage deployments with one connector entry each, and no federation feature? | 8/8: merges, collisions, precedence, people across companies, aliases, scoped refresh, outage ([federation.json](./results/federation.json)) |
| [warehouse/measure.py](./warehouse/measure.py) | How much do nested publications multiply data, and what does a content-addressed warehouse that every layer writes to hold instead? | Depth 3: 4.76× nested, 0.53× warehouse; a leaf change moves 35.9 KB, not 3.3 MB; grants hold ([warehouse.json](./results/warehouse.json)) |
| [adapters_demo.py](./adapters_demo.py) | Do Backstage providers run as Seikika connectors, and Seikika connectors as Backstage providers, unmodified? | 5/5: PuppetDB provider passes the conformance kit; git-files and the publication connector feed Backstage ([adapters.json](./results/adapters.json)) |
| [compat_demo.py](./compat_demo.py) | Does Backstage's own catalog client read a Seikika portal, with every entity passing Backstage's validators? | 12/12, with a real Backstage as the control ([compat-api.json](./results/compat-api.json)) |

## Layout

| Path | What it is |
|---|---|
| [stack.py](./stack.py), [backstage/](./backstage) | The pinned Backstage install, a catalog-only backend, and the three companies' catalogs (Acme, Globex, Initech) |
| [connectors/backstage-catalog.mjs](./connectors/backstage-catalog.mjs) | Seikika connector over a Backstage Catalog REST API; one entry per deployment |
| [connectors/seikika-publication.mjs](./connectors/seikika-publication.mjs) | Seikika connector over a Seikika report publication (a file or a served portal), children flattened |
| [portal/seikika.yaml](./portal/seikika.yaml) | The acquirer's portal: three connector entries and the map rules that do the federation |
| [warehouse/cas.py](./warehouse/cas.py) | The content-addressed store: chunks, refs with epochs, grants, reachability |
| [adapters/backstage-provider-host](./adapters/backstage-provider-host) | Backstage catalog modules run as one Seikika connector |
| [adapters/backstage-module-seikika](./adapters/backstage-module-seikika) | A Backstage backend module that runs Seikika connectors as entity providers |
| [compat-api/server.mjs](./compat-api/server.mjs), [compat-api/check.cjs](./compat-api/check.cjs) | Backstage's Catalog REST API answered from a served portal, and its check with `CatalogClient` and `catalog-model` |
| [fixtures/](./fixtures) | A stand-in PuppetDB for the provider host |

Ports used: 17101–17103 (the companies), 17110 (the Backstage hub), 17120 (PuppetDB), 17130 (the
shim), 18210 (`seikika serve`).
