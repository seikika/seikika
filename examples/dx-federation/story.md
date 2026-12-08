---
title: Federate team portals through DX custom tables
description: Publish each team's scores from GitHub Actions to DX custom tables under the repository's identity, build the organization's portal from them on GitHub Pages, and use the same rows in DX scorecards.
tool: DX
fixtureReport: false
---

Acme measures engineering with DX and runs CI on GitHub Actions. It has no server to run a portal on. A platform engineer wants each team's repository standards in one organization portal, and wants DX scorecards to require the same levels. Each team portal declares `portal.identity: {provider: github}`. In a workflow, `seikika report` asks GitHub for an OIDC token, verifies it, stamps the report with the repository's identity (`github:github.com/<repository id>`) and drops the token. The workflow deploys the report to the team's GitHub Pages site and stores the same `report.json` in DX custom tables with `seikika-dx publish`, keyed by that identity, so one team's workflow cannot overwrite another's by mistake and no token reaches the database. Once the teams are trusted to make no mistakes but not with the database, the platform engineer runs `seikika-dx serve` on Cloud Run as the only holder of the write credential, and each team sends it a GitHub OIDC token minted for it instead. The organization's repository runs an hourly workflow that reads each team's newest publication back through a `command` source. Its manifest pins each source's publisher, branch and workflow, and Seikika refuses any publication that does not match. The tables follow a schema contract, built into `seikika-dx`, that it migrates, verifies and guards with Seikika's schema-contract library, so teams on different versions of the fitting can share one database. Seikika knows nothing of DX: the fitting is a separate binary that reads and writes Seikika's `report.json`.

## Score a team from its fixtures

From a source checkout with the CLI built, run:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report lists `repo-hygiene (bronze: 1, silver: 1)`. `acme/ledger` stops at bronze: its CODEOWNERS mixes `@acme/payments` with `@dana`, and it has no licence. Outside GitHub Actions, the report names no publisher.

## Run the whole example against a stand-in for DX

With Postgres 16 binaries, `psql`, `openssl`, `git` and `jq` installed, run:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres set up as DX describes its Data Cloud database, and a stand-in for GitHub's OIDC provider that signs tokens with keys made by `openssl`. The real `seikika report` builds each team's report in a GitHub Actions environment. Both teams publish, and the first publish migrates the contract. The organization's portal reads both back: each child is `fresh`, and its digest equals the team's `report.json`. Then the script attacks the shared database:
- A forged token, or one for another audience, makes `seikika report` fail.
- Another repository publishing the same portal name lands under its own identity.
- A row relabelled to another publisher is refused by `read`, and a source pointed at the wrong publisher is refused by its pin.
- A publication from a feature branch is refused by the pin until main publishes again.
- Late runs are skipped, re-runs replace earlier attempts, and eight concurrent publishes keep the newest.

The script also evolves the schema. A newer client's additive migration leaves the old fitting writing and reading. One that raises `minWriter` stops old writers with exit 1 and leaves their reads working. An edited ledger checksum and a view column retyped by hand are both refused. The README's SQL checks return `PASS` for silver, `WARN` for bronze or a stale score, and `FAIL` otherwise. Success ends with `29 passed, 0 failed`.

The stand-ins reproduce what DX and GitHub document, not the services themselves. One DX `read_write` credential can still write every team's rows, because DX grants scopes to the whole schema, so the identity checks are safety rather than security. The README's threat table shows where they stop. [Example README](https://github.com/seikika/seikika/tree/main/examples/dx-federation) · [DX custom tables](https://docs.getdx.com/custom-tables/)
