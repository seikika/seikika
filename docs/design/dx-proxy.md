# DX Proxy: One Writer Holds the Credential, CI Jobs Present Their Identity

*Status: built ([D01M991K30PNS27D703TEJNK895](../decisions/D01M991K30PNS27D703TEJNK895.md)) as
`seikika-dx serve` in [`crates/seikika-dx`](../../crates/seikika-dx/README.md), with
`Verifier` in `crates/seikika-identity/src/presented.rs`. This document is about a tool: a
fitting between Seikika and DX custom tables that works without Seikika's server, and runs the
same in CI, in a container and on Cloud Run. The box parts it uses, portal identity and schema
contracts, are designed in [portal-identity.md](./portal-identity.md) and
[schema-contracts.md](./schema-contracts.md).*

## 1. Conclusion

Written directly, DX custom tables give every team a credential that can write any row. The
proxy takes it away: `seikika-dx serve` alone holds the `read_write` connection string, and a CI
job sends it an OIDC ID token minted for the proxy instead. The token decides who wrote a row,
the policy decides who may, and the rows are the ones a direct publish writes, so DX's checks
and the organization's pins do not change.

| | Direct (`DX_DATACLOUD_URL` in the job) | Through the proxy (`DX_PROXY_URL`) |
|---|---|---|
| Credential in a team's job | DX `read_write` connection string | None. A token that expires, for the proxy's audience alone |
| Who a row says wrote it | The report's claim, which the team built | The token's claim, which the proxy verified |
| Who may publish which portal, from which branch | Anyone with the secret, anything | The policy: repository id, portals, `ref`, `workflow`, `event` |
| Who may read | Anyone with the `read` secret | The policy's readers |
| Guarantee | Safety: honest mistakes do not cross teams | Security against teams. Not against the proxy's operator or DX's admin |
| Schema contract | Each client migrates and guards | The proxy migrates at start and guards each request |

One binary does both, so a team moves between them by setting one variable, and the proxy's
behaviour is tested by the same acceptance script as the direct path (§6).

## 2. Requests

| Request | Who | Answer |
|---|---|---|
| `POST /v1/publications` with a `report.json` | A publisher | 201 stored, 200 already stored or a newer run has published, 400 not a report, 401 no valid token, 403 the policy refuses, 409 a different report for this run's attempt, 413 over 16 MiB, 422 the report disagrees with the token |
| `GET /v1/publications/{portal}?publisher=ID` | A reader | The newest report's bytes, with `x-seikika-sha256`; 404 none |
| `GET /v1/audit` | A reader | `{ok, problems}`, as `seikika-dx audit` |
| `GET /healthz` | Anyone | The process is up |
| `GET /readyz` | Anyone | The database answers and its ledger admits this binary as a writer |

The client is the same binary: `seikika-dx publish|read|audit --url URL` asks the forge for a
token with the audience (by default the URL), refuses plain HTTP to anything but loopback,
follows no redirect, and checks what it reads again: the digest and that the report names the
publisher it asked for. A refusal exits 1 and a usage or transport error exits 2, as directly.

## 3. The policy

```yaml
audience: https://dx-proxy.acme.example     # tokens must be minted for this service alone
issuers:
  - {provider: github, issuer: https://token.actions.githubusercontent.com, authority: github.com}
  - {provider: gitlab, issuer: https://gitlab.acme.example, authority: gitlab.acme.example}
publishers:
  - id: github:github.com/812345601
    portals: [payments]
    attributes: {ref: refs/heads/main, workflow: .github/workflows/seikika.yml, event: push}
readers:
  - id: github:github.com/812345700
    attributes: {ref: refs/heads/main}
keep: 90                                     # generations kept per publisher and portal
```

Nothing is allowed that the policy does not name. It refuses unknown keys, an audience of
`seikika` (the audience `seikika report` asks for, so that a token stamped into a report's build
cannot be replayed here), a publisher with no portals, and a reader with portals. Identities are
repository ids, not names: a deleted repository's name can be taken, its id cannot.

## 4. Threat model

The security audit ([research log](../research-log/2026-12-07-identity-and-federation-security-audit.md),
"For the DX identity proxy") set the conditions; each is met and tested:

| Threat | Defence | Tested by (`examples/dx-federation/acceptance.py`) |
|---|---|---|
| A token minted for another service, such as `seikika report`'s, is presented | The audience must be the proxy's own; the policy refuses `seikika` as one | "the proxy refuses requests without a valid token minted for it" |
| A token from an issuer the attacker runs | The issuer comes from the policy; the token's `iss` only selects among those, then is verified. Keys come from that issuer's discovery document, whose `issuer` must match | The same case: a key the issuer does not publish, a broken signature, an expired token |
| A key id made up to make the proxy hammer the issuer | An unknown `kid` refetches the keys at most once a minute; keys are cached for 15 minutes | `presented.rs` unit tests |
| A team writes another team's rows | Every column comes from the verified token, never from the report; the report must agree | "a report must agree with the token it is sent with" |
| A fork's pull request, `pull_request_target`, a feature branch or another workflow holds a valid token for the base repository | The policy pins `ref`, `workflow` and `event` per publisher | "the proxy holds each publisher to its policy" |
| A token is replayed within its lifetime (about an hour on GitHub) | Rows are keyed by publisher, portal, run and attempt: the same report changes nothing, another is refused with 409, and an older run never replaces a newer one | "a replayed token can publish only its own run's report, once" |
| A reader is not who it claims, or a publisher reads | Readers are a separate list; the client re-checks digest and publisher | "only readers read through the proxy" |
| A large or slow request exhausts the proxy | The token is checked before the body is read; a declared length over 16 MiB is refused before reading, a streamed one at 16 MiB; tokens over 16 KiB are refused unparsed; every request has a 120 s deadline; the pool is bounded | "too large a report is refused before it is stored, and only after the token" |
| The credential or a token leaks through logs or errors | Logs are one JSON line per request with route, status, caller id and time; no header is logged. Database errors are scrubbed of user, password and host | "the proxy logs every request and never a token or the credential" |
| A machine between the proxy and DX takes the credential | `sslmode=require` by default; `verify-full` checks DX's certificate against the system's roots or `sslrootcert` | "with sslmode=verify-full the fitting checks DX's certificate" |
| A token is sent over plain HTTP or redirected elsewhere | The client refuses `http://` except to loopback and follows no redirect | "the proxy refuses requests without a valid token minted for it" |

Out of scope: the proxy's operator and DX's admin can still write any row, and a reader trusts
the proxy's answer (§7).

## 5. Running it

The binary needs its policy file, `DX_DATACLOUD_URL` in its environment (never an argument),
outbound HTTPS to the issuers and DX, and nothing else: no disk, no state between restarts. It
migrates the tables to its built-in contract at start, so deploy the proxy before upgrading
clients that need a newer contract.

| Where | How | Isolation |
|---|---|---|
| Cloud Run (or any container service) | The release's binary in a minimal image; `PORT` is honoured; the connection string from Secret Manager as an environment variable; `--connections` at most DX's limit divided by the maximum instances | The credential is only in the service; teams reach it over HTTPS |
| Beside `seikika serve` in one container | Both binaries in one image, the proxy on another port. One runner then serves the organization's portal and the DX proxy, as the deployment charter asks (one image) | The proxy's environment holds the DX secret; `seikika serve` does not need it |
| A step in a trusted CI job | `seikika-dx serve --listen 127.0.0.1:PORT` in a protected-branch job of the organization's repository, with the credential as that job's secret; other steps reach it on loopback | Only as strong as that job's isolation; useful to test a policy against real tokens before deploying it |

It stops on SIGTERM after finishing open requests, which is what Cloud Run sends before it
stops an instance. Health is `/healthz` for liveness and `/readyz` for readiness; readiness
fails while DX is unreachable or its ledger no longer admits this binary as a writer. A proxy
older than the store's `minWriter` refuses to start (exit 1), so a rollout of an older image
fails its health check instead of refusing every publish.

Cloudflare Workers cannot run a native binary; Cloudflare Containers can, and are a container
service as above. Neither was tried.

## 6. Verification

| What | Where | Result |
|---|---|---|
| Policy, report and contract units | `cargo test -p seikika-dx` | 11 passed |
| Presented-token verification | `cargo test -p seikika-identity` | passed |
| Proxy end to end: start, publish, refusals, policy, agreement, replay, readers, the organization's portal through the proxy, body limits, logs, SIGTERM, TLS to the database | `mise run acceptance:dx` (CI: the `acceptance` job) | 39 passed, 0 failed |

The stand-ins are a Postgres 16 shaped like DX Data Cloud and a GitHub OIDC issuer on loopback
([research log](../research-log/2026-12-07-seikika-dx-proxy-oidc-authenticated-writes-to-dx-custom-tables.md)).
No real DX or GitHub was used.

## 7. Limits

- **The proxy is trusted by readers.** A reader gets the proxy's answer; the stored bytes still
  carry the publisher's claim, not a signature a reader can check. Evidence a reader can verify
  without trusting the writer is [portal-identity.md](./portal-identity.md) §5.
- **One policy per proxy.** A policy change is a redeploy. There is no admin API.
- **No rate limit per caller.** The deadline, body cap and pool bound the work per request, not
  the number of requests; put the service behind the platform's limits.
- **No header timeout.** The deadline starts once a request's headers have arrived; a client that
  sends them slowly holds a connection until the platform's front end (Cloud Run's, or a load
  balancer) closes it. Do not expose the binary directly to the internet without one.
- **No negative cache for an issuer that is down.** While an issuer's keys cannot be fetched,
  each request naming that issuer tries again, for up to 20 s on a blocking thread.
- **Run ids order nothing.** As directly, ordering is the database's sequence; the run id only
  identifies a run's publication.
- **GitLab through the proxy** uses the adapter that was run against GitLab CE 19.6.2
  ([portal-identity.md](./portal-identity.md) §7); the proxy path itself was run only with the
  GitHub stand-in.

## Sources

- RFC 8725 (JWT best current practices) §2.1, §3.1, §3.9; RFC 7519 §4.1; OpenID Connect
  Discovery 1.0 §4.3.
- GitHub Docs, "About security hardening with OpenID Connect": audiences, `id-token: write`, the
  token request URL and claims.
- GitLab Docs, "OpenID Connect (OIDC) Authentication Using ID Tokens": `id_tokens` and `aud`.
- Google Cloud Run documentation, container runtime contract: `PORT`, SIGTERM before shutdown
  (secondary; read from memory of the docs, not re-fetched in this session).
- sqlx-postgres 0.9.1 source, `options/parse.rs`: `sslrootcert` is read as a file path, so
  libpq's `sslrootcert=system` needs translating.
