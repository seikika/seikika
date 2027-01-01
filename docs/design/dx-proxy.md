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
| `POST /v1/publications` with a `report.json` | A publisher | 201 stored, 200 already stored or a newer run has published, 400 not a report, 401 no valid token, 403 the policy refuses, 409 a different report for this run's attempt, 413 over 16 MiB, 422 the report disagrees with the token, 429 over the caller's limit, 503 the issuer's keys cannot be had |
| `GET /v1/publications/{portal}?publisher=ID` | A reader | The newest report's bytes, with `x-seikika-sha256`; 404 none |
| `GET /v1/audit` | A reader | `{ok, problems}`, as `seikika-dx audit` |
| `GET /healthz` | Anyone | The process is up |
| `GET /readyz` | Anyone | The database answers and its ledger admits this binary as a writer |

The client is the same binary: `seikika-dx publish|read|audit --url URL` asks the forge for a
token with the audience (by default the URL), refuses plain HTTP to anything but loopback,
follows no redirect, and checks what it reads again: the digest and that the report names the
publisher it asked for. A refusal exits 1 and a usage or transport error exits 2, as directly.

The client tries four times. It retries 429, 502, 503 and 504 and a proxy that does not answer,
after 2, 4 and then 8 s, or after the `Retry-After` the proxy sent if that is longer, and gives up
at once if the proxy asks it to wait over a minute. Retrying is safe because a publication is
idempotent per run attempt (§4): a publish that was stored before its answer was lost is answered
200 the second time. Every other answer is final.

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
limits: {requestsPerMinute: 600}             # per caller identity; the default
```

Nothing is allowed that the policy does not name. It refuses unknown keys, an audience of
`seikika` (the audience `seikika report` asks for, so that a token stamped into a report's build
cannot be replayed here), a publisher with no portals, a reader with portals, a limit of 0, and
an identity no issuer in the policy vouches for (`github:github.example/1` with only GitHub.com's
issuer), which no token could ever match. `seikika-dx serve --check --policy FILE` runs these
checks without the database and exits 0, or 2 with the reason: run it in the pull request that
changes the policy. Identities are
repository ids, not names: a deleted repository's name can be taken, its id cannot.

## 4. Threat model

The security audit ([research log](../research-log/2026-12-07-identity-and-federation-security-audit.md),
"For the DX identity proxy") set the conditions; each is met and tested:

| Threat | Defence | Tested by (`examples/dx-federation/acceptance.py`) |
|---|---|---|
| A token minted for another service, such as `seikika report`'s, is presented | The audience must be the proxy's own; the policy refuses `seikika` as one | "the proxy refuses requests without a valid token minted for it" |
| A token from an issuer the attacker runs | The issuer comes from the policy; the token's `iss` only selects among those, then is verified. Keys come from that issuer's discovery document, whose `issuer` must match | The same case: a key the issuer does not publish, a broken signature, an expired token |
| A key id made up to make the proxy hammer the issuer | An unknown `kid` refetches the keys at most once a minute, and never answers from stale keys; keys are cached for 15 minutes | `made_up_key_ids_refetch_the_keys_at_most_once_per_interval` in `crates/seikika-identity/src/tests.rs` |
| The issuer is down or slow | Keys fetched before keep verifying for up to 6 hours; a failed fetch is not retried for 10 s, doubling to 5 minutes; one fetch runs at a time and the rest wait for it. A token the proxy cannot check is answered 503 with `Retry-After`, never 401, so a client retries instead of reporting a bad token | `while_the_issuer_is_down_known_keys_keep_working_and_retries_back_off`, `an_issuer_never_reached_is_unavailable_not_invalid`, `concurrent_first_requests_wait_for_one_fetch`; "a caller over its limit gets 429, and an issuer that is down gives 503, not 401" |
| One caller floods the proxy | Each verified identity may make `limits.requestsPerMinute` requests a minute (600 by default), then gets 429 with `Retry-After`. Only identities the policy names are counted, so any repository that can mint a token cannot grow the table; the rest are refused by the policy | The same case |
| A team writes another team's rows | Every column comes from the verified token, never from the report; the report must agree | "a report must agree with the token it is sent with" |
| A fork's pull request, `pull_request_target`, a feature branch or another workflow holds a valid token for the base repository | The policy pins `ref`, `workflow` and `event` per publisher | "the proxy holds each publisher to its policy" |
| A token is replayed within its lifetime (about an hour on GitHub) | Rows are keyed by publisher, portal, run and attempt: the same report changes nothing, another is refused with 409, and an older run never replaces a newer one | "a replayed token can publish only its own run's report, once" |
| A reader is not who it claims, or a publisher reads | Readers are a separate list; the client re-checks digest and publisher | "only readers read through the proxy" |
| A large or slow request exhausts the proxy | The token is checked before the body is read; a declared length over 16 MiB is refused before reading, a streamed one at 16 MiB; tokens over 16 KiB are refused unparsed; a client has 15 s to send a request's headers and 120 s for the rest; at most 256 connections are served at once and more are closed as they arrive; the database pool is bounded | "too large a report is refused before it is stored, and only after the token" |
| The credential or a token leaks through logs or errors | Logs are one JSON line per request with route, request id, status, caller id and time; no header is logged. Database errors are scrubbed of user, password and host | "the proxy logs every request and never a token or the credential" |
| A machine between the proxy and DX takes the credential | The default `sslmode=verify-full` checks the host name and DX's certificate against the system roots or `sslrootcert` | "with sslmode=verify-full the fitting checks DX's certificate" |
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
| Cloud Run (or any container service) | The Seikika image, which carries `seikika-dx` in releases after 0.7.0, with `--entrypoint seikika-dx`, or the release's binary in a minimal image; `PORT` is honoured; the connection string from Secret Manager as an environment variable; `--connections` at most DX's limit divided by the maximum instances | The credential is only in the service; teams reach it over HTTPS |
| Beside `seikika serve` in one container | Both binaries are in the Seikika image; run the proxy on another port. One runner then serves the organization's portal and the DX proxy, as the deployment charter asks (one image) | The proxy's environment holds the DX secret; `seikika serve` does not need it |
| A step in a trusted CI job | `seikika-dx serve --listen 127.0.0.1:PORT` in a protected-branch job of the organization's repository, with the credential as that job's secret; other steps reach it on loopback | Only as strong as that job's isolation; useful to test a policy against real tokens before deploying it |

| Flag | Default | What |
|---|---|---|
| `--listen` | `0.0.0.0:$PORT`, or 8080 | Where to listen |
| `--connections` | 4 | Database connections; at most DX's limit divided by the maximum instances |
| `--max-clients` | 256 | Client connections served at once; more are closed as they arrive. Set it to the platform's concurrency or above |
| `--header-timeout` | 15 | Seconds a client has to send a request's headers |

Every answer carries `x-request-id`, and its log line the same `request`; a caller's own
`x-request-id` is kept if it is at most 64 letters, digits, `-`, `_` or `.`. A refused client
prints it, as `(request 18c2f…-7)`, so a failed CI step leads to its line in the proxy's log.

On SIGTERM it stops accepting, lets open requests finish for up to 8 s and exits 0; Cloud Run
kills an instance 10 s after it sends SIGTERM. Health is `/healthz` for liveness and `/readyz` for readiness; readiness
fails while DX is unreachable or its ledger no longer admits this binary as a writer. A proxy
older than the store's `minWriter` refuses to start (exit 1), so a rollout of an older image
fails its health check instead of refusing every publish.

Cloudflare Workers cannot run a native binary; Cloudflare Containers can, and are a container
service as above. Neither was tried.

## 6. Verification

| What | Where | Result |
|---|---|---|
| Policy, report, contract, request-id and client-retry units | `cargo test -p seikika-dx` | 19 passed |
| Presented-token verification: audience, issuer, made-up key ids, an issuer outage, concurrent first requests | `cargo test -p seikika-identity` | 20 passed |
| Proxy end to end: policy check, start, publish, refusals, policy, agreement, replay, readers, the organization's portal through the proxy, body limits, rate limit, an issuer that is down, logs, SIGTERM, TLS to the database | `mise run acceptance:dx` (CI: the `acceptance` job) | 40 passed, 0 failed |

The stand-ins are a Postgres 16 shaped like DX Data Cloud and a GitHub OIDC issuer on loopback
([research log](../research-log/2026-12-07-seikika-dx-proxy-oidc-authenticated-writes-to-dx-custom-tables.md)).
No real DX or GitHub was used.

## 7. Limits

- **The proxy is trusted by readers.** A reader gets the proxy's answer; the stored bytes still
  carry the publisher's claim, not a signature a reader can check. Evidence a reader can verify
  without trusting the writer is [portal-identity.md](./portal-identity.md) §5.
- **One policy per proxy.** A policy change is a redeploy. There is no admin API.
- **Limits are per instance.** The rate limit counts in each instance's memory, so N instances
  allow N times the limit, and a request that carries no valid token is refused before it is
  counted. Unauthenticated floods are the platform's to absorb (Cloud Run's front end, or a load
  balancer with its own limits); do not expose the binary to the internet without one.
- **Key fetches still block a thread.** The verifier fetches an issuer's keys with a blocking
  client on Tokio's blocking pool, for up to 20 s; only one fetch runs at a time, so a slow
  issuer holds one thread, and requests that already have keys do not wait.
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
