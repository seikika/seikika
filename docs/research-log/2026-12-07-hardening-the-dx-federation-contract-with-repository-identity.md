---
date: 2026-12-07
---

# Hardening the DX federation contract with repository identity

**The DX fitting now keys publications by the GitHub repository that signed them, and treats the shared tables as a versioned contract.** `examples/dx-federation/acceptance.py` ran 31 cases on Linux x86-64, with `seikika` built from this branch, Postgres 16.15, OpenSSL 3.0.13 and Python 3.13.18: `31 passed, 0 failed`. Neither DX nor GitHub was used. A stand-in played GitHub's OIDC provider, serving an OpenID configuration, a JWKS and the job token endpoint, with RSA keys made by `openssl genpkey` and signatures from `openssl dgst -sha256 -sign`.

## Sources read

These pages were read on 2026-12-07 from raw.githubusercontent.com: github/docs `main` a5abcc60 and actions/toolkit `main` 0c3a9c33. docs.github.com and token.actions.githubusercontent.com were not reachable from the sandbox.

| Fact | Source | Effect on the design |
|---|---|---|
| A job requests a token at `$ACTIONS_ID_TOKEN_REQUEST_URL&audience=…` with `Authorization: bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN`. The response's `value` is the token. The job needs `id-token: write` | `content/actions/reference/security/oidc.md`; toolkit `packages/core/src/oidc-utils.ts` | The fitting requests the token the same way. The audience is `seikika-dx:v1:` + SHA-256 of the statement |
| The documented claims include `repository_id`, `repository_owner_id`, `run_id`, `run_number`, `run_attempt`, `workflow_ref`, `ref` and `event_name`. `sha` and `ref_protected` are not in the table | `oidc.md` | Only documented claims are required. `sha` is stored when present, otherwise `workflow_sha` |
| `run_id` is "a unique number for each workflow run within a repository". It is not documented as increasing | `data/reusables/actions/run_id_description.md` | `run_id` identifies a run. Publications are ordered by a write sequence instead |
| Issuers: `https://token.actions.githubusercontent.com`, an enterprise slug variant, and GHE.com and GHES variants | `oidc.md` | `--issuer` |
| The documented examples have `exp - iat` = 300 s. A real token in GitHub's debugger README had 21600 s | `openid-connect.md`; github/actions-oidc-debugger README (secondary) | A stored token is treated as a live credential until it expires. It is masked in the log, and its audience is unique to one report |
| Artifact attestations need GitHub Enterprise Cloud for private repositories | `data/reusables/gated-features/attestations.md` | Recorded as an alternative, not the default |
| Postgres keeps a replaced view's existing columns: same names, order and types, with new columns only at the end | postgres `doc/src/sgml/ref/create_view.sgml` | The `custom.seikika_v1_*` views are the read contract. Postgres itself refuses a breaking change |
| Flyway stores a checksum per applied migration and fails validation when it changes | flyway/flywaydb.org `documentation/command/validate.md` (archived docs) | `custom.seikika_dx_migrations` stores a SHA-256 per migration, and every client checks it |

The Fowler (IntegrationDatabase, ParallelChange, TolerantReader) and Confluent compatibility-type references were read only as search-engine snippets.

## Found while building

- **Postgres folds a constant cast at plan time.** The assertions abort a transaction by casting a message to `integer`. `SELECT CASE WHEN cond THEN NULL ELSE ('msg')::integer END` raised the error even when `cond` held. `SELECT (CASE WHEN cond THEN NULL ELSE 'msg' END)::integer` raises it only when `cond` is false. This avoids PL/pgSQL, which a DX DB user may not be allowed to use.
- **`iat` cannot order publications.** In the first concurrent run, a job that asked for its token earlier could commit later, so its older run became current. Publications are now ordered by an identity column assigned under a per-portal advisory lock. Under the same lock, a writer refuses a run older than one the same workflow has already published. The repeated run published 8 jobs, skipped 6 as stale, and left run 23 current for both teams.

## Mutation check

Six safeguards in `seikika_dx.py` were disabled one at a time, and the acceptance script was rerun after each.

| Safeguard disabled | Case that failed |
|---|---|
| The RSA signature comparison | "a token GitHub did not sign…": a stranger's key was accepted |
| The audience check | The same case: another audience was accepted |
| The stale-run guard | "a run that finishes after a newer run…" and the concurrency case |
| The migration checksum check | "an edited migration…" |
| The check that each column equals its claim | "readers refuse publications whose rows and token disagree" and "age comes from GitHub's signed iat" |
| The final repository-id comparison in `verify_row` | None |

The last one is redundant with the rest. A pinned reader selects rows by `publisher = github:<id>`, and the column-to-claim check already refuses a row whose `publisher` does not match its token.

## Not verified

- **GitHub's OpenID configuration** was not read: its `jwks_uri` host, `claims_supported` and the signing algorithm. The fitting requires the `jwks_uri` to be on the issuer's host, and accepts only RS256 (GitHub's example header).
- **DX permissions:** whether a DX `read_write` user may create views and indexes and run `\copy`, and whether a `read` user can read them.
- **Real runs:** a token from a real GitHub Actions run, and a run against a real DX instance, are the next checks.
