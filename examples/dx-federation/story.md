---
title: Federate team portals through DX custom tables
description: Publish each team's scores from GitHub Actions to DX custom tables, build the organization's portal from them on GitHub Pages, and use the same rows in DX scorecards.
tool: DX
fixtureReport: false
---

Acme measures engineering with DX and runs CI on GitHub Actions. It has no server to run a portal on. A platform engineer wants each team's repository standards in one organization portal, and wants DX scorecards to require the same levels. Each team repository scores itself in a workflow, deploys the report to its own GitHub Pages site, and stores the same `report.json` in DX custom tables with `seikika_dx.py publish`. The organization's repository runs an hourly workflow. It reads each team's newest publication back out of DX through a `command` source that runs `seikika_dx.py read`, and deploys the organization's portal to GitHub Pages. Seikika knows nothing of DX: the fitting uses the Python standard library and `psql`.

## Score a team from its fixtures

From a source checkout with the CLI built, run:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report lists `repo-hygiene (bronze: 1, silver: 1)`. `acme/ledger` stops at bronze: its CODEOWNERS mixes `@acme/payments` with `@dana`, and it has no licence.

## Run the whole example against a stand-in for DX

With Postgres 16 binaries, `psql` and `jq` installed, run:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres set up as DX describes its Data Cloud database: a `custom` schema, a `read_write` user that publishes and a `read` user that reads. Both teams publish, and the organization's portal reads both back, with each child `fresh` and its digest equal to the team's `report.json`. The SQL checks in the README return `PASS` for silver, `WARN` for bronze and `FAIL` for a repository with no level or no score. Then the script tampers with a publication: that team becomes `unavailable` with `does not match its SHA-256`, the other team is still shown, and the workflow logs a warning. When no team can be read, the workflow stops before deploying, so the last portal stays up. Success ends with `18 passed, 0 failed`.

The stand-in reproduces what DX documents, not DX itself. It assumes that the `read` user can read tables the `read_write` user creates. One `read_write` user can write every team's rows, because DX grants scopes to the whole schema. The README lists these limits and the setup steps for a real DX instance. [Example README](https://github.com/seikika/seikika/tree/main/examples/dx-federation) · [DX custom tables](https://docs.getdx.com/custom-tables/)
