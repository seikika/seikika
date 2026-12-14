# seikika-dx

[Compare a Seikika publication with a DX Fabric scorecard](https://seikika.com/compare/dx-fabric/).

Carries Seikika report publications through [DX](https://getdx.com) custom tables, so that team
portals built in CI and an organization's portal can share DX's database, and DX's scorecards and
Data Studio can query the levels and rule outcomes. This crate is about a tool: a fitting between
Seikika's `report.json` and Postgres tables in DX's `custom` schema. Taken out of Seikika it still
works: the same binary, its own policy file, the same rows.

```sh
# Direct, with a DX DB user's connection string (never an argument):
DX_DATACLOUD_URL=postgres://… seikika-dx publish out/report.json --keep 90
DX_DATACLOUD_URL=postgres://… seikika-dx read --portal payments --publisher github:github.com/812345601
DX_DATACLOUD_URL=postgres://… seikika-dx audit | migrate | verify --as reader

# The proxy: the only holder of the read_write credential.
DX_DATACLOUD_URL=postgres://… seikika-dx serve --policy policy.yaml

# Through the proxy, with the CI job's OIDC ID token instead of a credential:
seikika-dx publish out/report.json --url https://dx-proxy.acme.example
```

Exit status is 0 on success (and when a newer run has already published), 1 when something is
refused or missing, and 2 on a usage or connection error.

- **Identity.** Rows are keyed by the publisher's portal identity, `github:github.com/<repository
  id>`. Directly it comes from the report, which `seikika report` stamped. Through the proxy it
  comes from the token, which the proxy verified against an issuer its policy trusts, and the
  report must agree.
- **Schema contract.** The tables' contract, [`contract/schema-contract.yaml`](contract/schema-contract.yaml),
  is built into the binary. Every transaction runs its guard first, so clients of different
  versions share one database safely; `--contract FILE` tries a newer one.
- **Proxy.** `serve` checks tokens, its policy (repository ids, portals, `ref`, `workflow`,
  `event`), body size and time, and a per-caller rate limit, then writes the same rows a direct
  publish would. It keeps verifying with known keys while an issuer is down and answers 503 with
  `Retry-After` when it cannot check a token, which the client retries. It logs one JSON line per
  request, with a request id it also returns, and no token, and drains for 8 s on SIGTERM.
  `serve --check` checks a policy without the database. It runs on Cloud Run, in a container beside
  `seikika serve`, or as a CI step.

This Rust crate is part of the Seikika framework. Use it when running a DX integration.

## Where to start

- [Example: federate portals through DX custom tables](https://github.com/seikika/seikika/blob/main/examples/dx-federation/README.md)
- [DX proxy design and threat model](https://github.com/seikika/seikika/blob/main/docs/design/dx-proxy.md)
- [Schema contracts](https://github.com/seikika/seikika/blob/main/docs/design/schema-contracts.md)
- [Portal identity](https://github.com/seikika/seikika/blob/main/docs/design/portal-identity.md)
