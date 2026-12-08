---
date: 2026-12-07
---

# seikika-dx proxy: OIDC-authenticated writes to DX custom tables

**`seikika-dx serve` holds DX's `read_write` credential alone and admits CI jobs by OIDC ID
tokens minted for it. Against a Postgres 16 stand-in for DX Data Cloud and a loopback GitHub OIDC
issuer, `examples/dx-federation/acceptance.py` passed `39 passed, 0 failed`, including 10 proxy
cases and a TLS case. `cargo test -p seikika-dx`: 11 passed. No DX instance and no real GitHub
were used.** ([D01M991K30PNS27D703TEJNK895](../decisions/D01M991K30PNS27D703TEJNK895.md),
[design](../design/dx-proxy.md))

## What was run

Linux x86-64, Rust workspace at 0.7.0 on this branch, `cargo build -p seikika-cli -p seikika-dx`,
then `python3 examples/dx-federation/acceptance.py`. The proxy ran as a child process on
loopback with a policy trusting the stand-in issuer, one publisher per team pinned to
`ref: refs/heads/main`, the workflow and `event: push`, and the organization's repository as the
only reader.

| Case | Observed |
|---|---|
| Start, readiness, publish with no database credential in the job | `/readyz` 200; `published payments as github:github.com/812345601 (github-oidc)`; the row's `via` is `github-oidc` |
| No token; a token for `seikika`; expired; bad signature; a key the issuer does not publish; not a JWT | 401 each, nothing stored. `--url http://dx-proxy.example` exits 2 before sending |
| Another repository; another team's portal; a feature branch; `pull_request` | Exit 1 with the policy's reason, e.g. `the token's event is pull_request, not push`; nothing stored |
| Another publisher's report, or another run's, with a valid token | Exit 1: `the report names …, but the token is …'s`; `the report says run 7000058, but the token says 7000057` |
| One token replayed | Same bytes: 200 `already`; other bytes for that run: 409 |
| Reader vs publisher | The reader gets byte-identical output and the same audit as direct; a publisher reading: exit 1 |
| The organization's portal with command sources pointed at the proxy | Both teams `fresh`, digests equal; the source env carries no database URL |
| Declared body of 16 MiB + 1 | 413 with a token, 401 without, before any body is read |
| Logs | One JSON line per request; no issued token, signature, user or password in the log |
| SIGTERM | Exit 0 |
| A level-1 proxy against a store whose `minWriter` is 3 | Refuses to start, exit 1, naming contract level 3 |

## Findings fixed while testing

- **A body over the cap was read before refusing.** With only a streaming limit, the proxy read
  16 MiB, answered 413 and closed with unread data, and the client saw a connection reset
  instead of the status. A declared `Content-Length` over the cap is now refused before the
  body is read.
- **Readiness checked the wrong role.** `/readyz` guarded as a reader, so a proxy the ledger no
  longer admitted as a writer reported ready and then refused every publish. It now guards as a
  writer.
- **`sslrootcert=system` failed.** With Postgres serving TLS from the stand-in CA,
  `sslmode=verify-full&sslrootcert=<ca>` verified; `verify-full` alone refused with
  `invalid peer certificate: UnknownIssuer`, as it should; but libpq's
  `sslrootcert=system` failed with `No such file or directory`, because sqlx 0.9.1
  (`options/parse.rs`) reads it as a path. `seikika-dx` now drops `sslrootcert=system`, which
  leaves sqlx on the system's roots, the meaning libpq gives it.
- **Command sources cannot pass `SEIKIKA_*` variables,** so the client's are `DX_PROXY_URL`,
  `DX_PROXY_AUDIENCE` and `DX_ID_TOKEN`. Lower-case names such as `no_proxy` are refused by the
  manifest schema for a source's `env`; `NO_PROXY` alone sufficed.

## Not verified

- A real DX Data Cloud database, GitHub's issuer, or GitLab's issuer through the proxy.
- Cloud Run or any container deployment; the design's deployment table is from documentation.
