---
date: 2026-12-06
---

# Radical compatibility with Backstage: federation as connectors, a shared warehouse, adapters both ways


**Question.** Can Seikika be a drop-in for Backstage at Backstage's stable seams, can federation
be built from connectors, does a shared warehouse remove federation's duplication, and do connector
adapters work in both directions? Design: [backstage-compatibility.md](../design/backstage-compatibility.md);
decision D01M96M10XSZJYC4C76G674BR14; harness: [experiments/backstage-compat](../../experiments/backstage-compat/README.md).

**Environment.** Cloud session, Node 22 and npm through the session proxy, Python 3.13, a
`cargo build` of this branch. Backstage from npm: `plugin-catalog-backend` 4.0.6,
`backend-defaults` 0.19.1, `backend-plugin-api` 1.12.0, `catalog-client` 1.16.4, `catalog-model`
1.10.3, `plugin-catalog-node` 3.0.0, `plugin-catalog-backend-module-puppetdb` 0.2.28, with
`better-sqlite3` 12.11.1 in memory.

**What was run and what it showed** (`experiments/backstage-compat/run.sh`; results in `results/`):

| Proof | Result |
|---|---|
| `surface_churn.py` over 15 packages' CHANGELOGs since 2024-12-01 | breaking entries: data 0 (22 releases), wire 1 (17), implementation 17 (52), extension 54 (204); `frontend-plugin-api` 38 alone. Re-packed from npm and re-run: identical |
| `federation_demo.py`: one portal, three Backstage catalogs, one connector entry each | 8/8; 7 records → 6 components; refresh by id 0.6 s; report 0.55 s; conformance kit 21 passed |
| `warehouse/measure.py`: 4, 13 and 40 real portal reports | nested 2.21×, 3.47×, 4.76× the leaves' bytes; warehouse 0.67×, 0.56×, 0.53×; a leaf change at depth 3 moves 35.9 KB vs 3.3 MB; laundering, rewinds and grants by a non-owner refused |
| `adapters_demo.py`: PuppetDB provider in Seikika; git-files and the publication connector in Backstage | 5/5; the provider passes the conformance kit 12/0 |
| `compat_demo.py`: Backstage's `CatalogClient` and validators against the shim | 12/12, control (a real Backstage) passes the same validation |

**What did not work first, and the fixes.**

- Map rules cannot read `policy`; the alias table became a CEL map literal.
- A relative connector `package:` resolves against the working directory; the demos run from the
  experiment root.
- `seikika report` needs `seikika-connector-runner` and `-assessments` built even for a portal that
  uses neither (the injected `seikika` connector); `--skip runner` does not help.
- `entity.system != null` on an absent field evaluates to unknown, which scored a component with
  no system as silver; `has(entity.system)` fixed it.
- Backstage's `NoForeignRootFieldsEntityPolicy` rejects `relations`, which the catalog adds after
  validation; the check validates the authored entity, and the same check passes on a real
  Backstage.
- A Seikika namespace with a dot is not a valid Backstage namespace; the shim maps it to
  `[a-z0-9-]`.
- The PuppetDB module refuses to start without a `schedule`; the host gives it one and replaces
  the scheduler.

**Review.** An independent Open Code Review of the staged code found 13 issues. Fixed before the
commit, with every proof re-run: the provider host reported an empty, complete snapshot when no
provider registered; the outage claim did not show the portal tried the stopped deployment; the
warehouse returned a count of new blobs (a dedup oracle), let any caller grant, reused the
JSON Schema `$ref` key as its pointer, and let the same version be overwritten with other content;
the demos could leave servers running on their ports, keep a previous run's results after a crash,
and match an earlier log line. Not fixed, and recorded as limits in the design: the prototype store
does not authenticate its callers, and the id-to-name mapping can collide.
