---
date: 2026-12-07
---

# DX custom tables as a federation store, with GitHub Actions and Pages

**DX custom tables can carry Seikika publications between portals with no change to Seikika.** `examples/dx-federation` is a fitting, `seikika_dx.py`, plus two team portals and an organization portal, with their GitHub Actions workflows. `examples/dx-federation/acceptance.py` ran all 18 of its cases against a Postgres 16.15 stand-in for DX Data Cloud, on Linux x86-64, with `seikika` 0.7.0 built from this branch: `18 passed, 0 failed`. No DX instance was used.

## What DX documents

Read on 2026-12-07 from docs.getdx.com:

| Fact | Where |
|---|---|
| Custom tables are Postgres tables in the `custom` schema of the DX Data Cloud database. Only that schema may be used, and foreign keys to DX-managed tables are not supported | [Custom tables](https://docs.getdx.com/custom-tables/) |
| A DX admin creates a DB user under DB Access, DB Users, with `read` or `read_write` scope. A `read_write` user may create tables in `custom` and write to them. The credentials are one connection string, whose host name is stable and whose IP address is not | [Custom tables](https://docs.getdx.com/custom-tables/) |
| Custom tables can be queried in Data Studio and joined with tables from connectors | [Custom tables](https://docs.getdx.com/custom-tables/) |
| A scorecard check is SQL with `$entity_identifier`, used as a value (`CONCAT('%', $entity_identifier, '%')` in DX's examples). It returns a `status` of `PASS`, `WARN` or `FAIL` and an optional `output`, and should always return a row | [Writing checks](https://docs.getdx.com/scorecards/writing-checks.md) |
| `repos` has `source`, `organization`, `name` and `source_table_id`. `github_pulls` has `repository_id`, `merged` and `open_to_merge` (seconds) | [Schema](https://docs.getdx.com/schema/) |
| `queries.datafeed` returns at most 1,000 rows of a saved query, so it was not used to read reports back | [queries.datafeed](https://docs.getdx.com/webapi/methods/queries.datafeed.md) |

The docs do not say whether a `read` user can read tables that a `read_write` user creates. The stand-in grants it with `ALTER DEFAULT PRIVILEGES`, and the README tells operators to check it on their instance.

## The stand-in

The stand-in is `initdb -A scram-sha-256` with an admin user and a `dxdc` database. It has a `custom` schema, and `dx_rw` has `USAGE, CREATE` on it. `dx_ro` has `USAGE`, plus `SELECT` on the tables `dx_rw` creates. `repos` and `github_pulls` exist with the documented columns only, readable by both users, and `CREATE` on `public` is revoked.

## What the cases showed

- Payments' and platform's fixture reports were published as generations 10 and 11: 2 levels and 8 rule outcomes each. `read` with the read user printed each `report.json` byte for byte.
- Publishing generation 10 again left 16 rule outcomes. Generation 5, published afterwards, did not replace generation 10.
- With `GITHUB_RUN_NUMBER=12` and the run variables set, the row recorded generation 12, the run URL and the commit.
- `publish` as the read user exited 2 with `permission denied for schema custom`, and wrote nothing.
- `seikika report examples/dx-federation/org -o web` read both children with `status: fresh` and `transport: command`. Each `digest` equalled the SHA-256 of the team's `report.json`. The `org.yml` gate step, run with `bash -eo pipefail` as GitHub runs it, printed nothing and exited 0.
- The README's four SQL blocks were extracted by their markers and run as the read user. The level check gave PASS (silver), WARN (bronze), FAIL (`none`), and FAIL with `not scored by Seikika` for an unscored identifier. The `has-license` check gave FAIL with `no readable LICENSE at the root`. The merge-time query gave 5.0, 10.0 and 40.0 hours for silver, bronze and none: it ignored a pull request merged 90 days ago and a GitLab repository with the same name. The trend query gave one row per level for the day.
- After one byte was appended to payments' stored report, `read` exited 1 with `does not match its SHA-256`. The org report still built, with payments `unavailable` and platform `fresh`, and the gate warned and exited 0.
- With platform's `published_at` set 8 days back, `--max-age 7d` exited 1. With payments still tampered, the gate warned twice and exited 1, so the deploy job would not run.
- A wrong password exited 2. The error read `connection to server at "<host>"` and `user "<user>"`. Neither the stderr nor the org report contained the user name, the address or the password.
- A closed port exited 2. An unknown portal exited 1 with `no publication`. A JSON file without `scores` exited 2, and so did an invalid portal name.
- Three publishes with `--keep 2` left generations 21 and 22 in all three tables, and payments' rows untouched.

The workflows passed `actionlint` 1.7.12. `zizmor` 1.32.0 reported only `unpinned-uses` on the `ACTION_SHA` placeholders, and was clean once a full SHA replaced them. The workflows did not run on GitHub here.

## Limits

DX was not reached. The checks above show that the fitting and Seikika behave as the docs describe the database, not that DX behaves as described. Scope grants, TLS (`sslmode=require` is the fitting's default), the scorecard engine's substitution and Data Studio's SQL dialect need a run on a DX instance.
