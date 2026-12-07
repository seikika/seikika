---
date: 2026-12-07
---

# Portal identity and schema contracts in core

**Conclusion.** Portal identity and schema contracts now live in core, and the DX example is an
adapter on both. A portal's identity is its repository's id, claimed where the report is built
and pinned by the parent. No forge token is stored. A shared database's schema is a contract file
that CI checks against the merge base. The behaviors below were exercised by tests in this
session; GitLab and real GitHub runs were not.

## What was built and how it was checked

| Piece | Check | Result |
|---|---|---|
| `seikika-identity`: `PortalId`, `Provider`, `check`, `Github`, `Gitlab`, `Declared`, `CommandProvider` | `cargo test -p seikika-identity` with a loopback stand-in issuer serving discovery, JWKS and the Actions token endpoint, RSA keys from aws-lc-rs | 9 passed: OIDC claim (`via: github-oidc`, no token in the claim), environment fallback, GitLab ID token and environment, seven forged or misdirected tokens refused (another key, another audience, expired, another issuer, `alg: none`, HS256, unknown `kid`), a contradicting `GITHUB_REPOSITORY_ID`, pins, declared identities, a command provider's claim and evidence verdicts |
| Parent pins in `ReportPublications` | `cargo test -p seikika-api --lib publications` | A pinned source accepts its publisher and shows `{id, via, verified}`; another id, no publisher, or another pinned `ref` is refused and the last publication stays |
| Manifest: `portal.identity`, `reportSources.<key>.publisher`, `federation.identityProviders` | Three cases in `crates/seikika-model/tests/failing/` | Unknown provider, an option the provider does not take, and `evidence: required` with no verifying provider are each reported |
| `seikika-store::schema_contract` | 12 unit tests | Loading, every problem in a bad file, additive changes, edited and removed migrations, renamed contracts, breaking view and table changes with and without raised levels, unmigrated relation changes, ledger admission, drift and gaps, guard SQL |
| `seikika contract check --against` | `crates/seikika-cli/tests/schema_contract.rs` against temporary git repositories | Unchanged and additive pass; an edited migration and a dropped view column exit 1; raising `minReader` passes; an unknown revision exits 2 |
| DX example as an adapter | `mise run acceptance:dx`: Postgres 16 as DX's database, stand-ins for DX's API and GitHub's OIDC issuer | 29 passed: publications keyed by `publisher.id`, the org pinning each team's publisher, an additive migration 2 with a level-1 client still working, a `minWriter` 3 refusing the old writer but not its readers, an edited ledger checksum and a view column retyped behind the contract each refused, and a wrong password reported without the host, user or password |
| `PgStore`'s own contract | `the_store_declares_its_own_migrations_as_a_contract` and `mise run check:schema-contracts HEAD` | Its six migrations load and match `MIGRATIONS` in order |

## Found while building

- A token's header and signature without its payload cannot be verified: the forge serializes the
  payload, so the verifier cannot rebuild it (RFC 7515 Appendix F applies only when it can). The
  sound version of "store the signature, not the body" is a signature over the report's digest
  by a key bound to the workload, as Sigstore issues. Recorded in
  D01M98P6QSRGD4PP6727QGPHFPX.
- The DX rebuild found three gaps in the core, each fixed: `guard` failed with Postgres's own
  "relation does not exist" when the ledger was missing (it now asserts the ledger first, with a
  `seikika-contract:` message); `migrate` ran `CREATE TABLE IF NOT EXISTS` every time, which needs
  CREATE on the schema even when the ledger exists (it now creates it only when missing); and
  connection errors named the database user (now redacted with the password).
- `maxStaleness` cannot age a `seikika report` publication: it has no `publication.asOf`, so the
  source falls back to when it was confirmed. Recorded in the DX example's README.
- The CLI's command capture for the `cli-skill` scorecard lists parents of nested commands in a
  regular expression in `.seikika/seikika.yaml`; `contract` had to be added there before its
  skills were found.

## Not verified

- GitLab's ID token claims and CI variables were written from its documentation as remembered,
  not read again or run against an instance.
- GitHub's real discovery document and JWKS host, and a real Actions run with `id-token: write`.
- `seikika contract` against DX itself: whether DX DB users may take advisory locks, create the
  ledger and views.
