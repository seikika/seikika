---
title: Federate team portals through DX custom tables
description: Publish each team's scores from GitHub Actions to DX custom tables, signed by GitHub, build the organization's portal from them on GitHub Pages, and use the same rows in DX scorecards.
tool: DX
fixtureReport: false
---

Acme measures engineering with DX and runs CI on GitHub Actions. It has no server to run a portal on. A platform engineer wants each team's repository standards in one organization portal, and wants DX scorecards to require the same levels. Each team repository scores itself in a workflow, deploys the report to its own GitHub Pages site, and stores the same `report.json` in DX custom tables with `seikika_dx.py publish`. The publish step asks GitHub for an OIDC token whose audience commits to the report's SHA-256. It keys the rows by the repository id in that token, so one team's workflow cannot overwrite another's. The organization's repository runs an hourly workflow that reads each team's newest publication back through a `command` source. `seikika_dx.py read` prints it only if GitHub signed it for the repository the source pins, from the main branch's workflow, within seven days. Seikika knows nothing of DX: the fitting uses the Python standard library and `psql`.

## Score a team from its fixtures

From a source checkout with the CLI built, run:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report lists `repo-hygiene (bronze: 1, silver: 1)`. `acme/ledger` stops at bronze: its CODEOWNERS mixes `@acme/payments` with `@dana`, and it has no licence.

## Run the whole example against a stand-in for DX

With Postgres 16 binaries, `psql`, `openssl` and `jq` installed, run:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres set up as DX describes its Data Cloud database, and a stand-in for GitHub's OIDC provider that signs tokens with keys made by `openssl`. Both teams publish. The organization's portal reads both back: each child is `fresh`, and its digest equals the team's `report.json`. Then the script attacks the shared database:
- A workflow publishing under another team's portal name lands under its own repository id.
- A branch, a pull request or another workflow is refused.
- Seven forged tokens are refused.
- A replayed or relabelled publication is refused when read.
- A repository recreated under a reused name is refused unless the source pins the repository id.
- An eight-day-old signature is stale, whatever the database's clock says.

The script also evolves the schema. A newer additive migration leaves older clients working. One that breaks older writers stops them with exit 2, and an edited migration stops everyone. The README's SQL checks return `PASS` for silver, `WARN` for bronze or a stale score, and `FAIL` otherwise. Success ends with `31 passed, 0 failed`.

The stand-ins reproduce what DX and GitHub document, not the services themselves. One DX `read_write` credential can still write every team's rows, because DX grants scopes to the whole schema, so the identity checks are safety rather than security. The README's threat table shows where they stop. [Example README](https://github.com/seikika/seikika/tree/main/examples/dx-federation) · [DX custom tables](https://docs.getdx.com/custom-tables/)
