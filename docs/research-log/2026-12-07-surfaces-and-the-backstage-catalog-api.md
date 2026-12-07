---
date: 2026-12-07
---

# Surfaces and the Backstage Catalog API

**Result: Backstage's own `@backstage/catalog-client` 1.16.4 and `@backstage/catalog-model` 1.10.3
read the three-company example through `seikika-surface-backstage`, behind `seikika serve`, and
all 11 claims of `check.cjs` hold.** The surface is a separate program that reads `/v1` as each
caller with a per-request credential, so core gained no Backstage code
(D01M96X8TGAM7WXTFXRARRX1PCQ). Design: [surfaces.md](../design/surfaces.md).

## What was checked

| Check | Command | Result |
|---|---|---|
| The proxy and the surface credential, through the echo surface | `cargo test -p seikika-surface` | 3 unit, 6 proxy and 1 doc test pass |
| The surface credential in each auth mode, its scope, and that it cannot be guessed or reused | `cargo test -p seikika-authz --test authn` | 14 pass |
| `include=relations` hides relations to entities the caller cannot view (OpenFGA, repositories restricted to their owners) | `cargo test -p seikika-api --test authz listed_relations` | Pass |
| The Backstage envelope, names, filters, ordering, facets, config and cursors | `cargo test -p seikika-surface-backstage` | 11 unit and 5 end-to-end tests pass |
| The example served over three live stand-in deployments, read back through the surface, with Backstage's client and validators | `BACKSTAGE_NODE_PATH=<install>/node_modules scripts/backstage-acceptance.sh` | `11 claims hold with @backstage/catalog-client`; `served 19 entities at /x/backstage/api/catalog`; `ok: 19 entities from three deployments` |
| The guide's commands, from fixtures and without Backstage | `SEIKIKA_CONNECTORS=off seikika serve examples/backstage-federation --fixtures` and the `curl` commands in `connectors/backstage/surface.md` | Output as printed on the page; an unsigned request gets 401 |

The claims, from `experiments/backstage-compat/compat-api/check.cjs` with the `sign-in.cjs`
preload on Node 22.23.5:

| Claim | Result |
|---|---|
| Every entity passes Backstage's entity policies and kind validators (19: API 1, Component 6, Group 6, System 2, User 4) | pass |
| `getEntityByRef('component:acme/payments')` | pass |
| `getEntities` with `kind` and `spec.lifecycle` filters | pass |
| A `relations.ownedBy` filter | pass |
| `queryEntities` pages 6 components over 3 pages, in name order | pass |
| `getEntitiesByRefs` answers in order, with `null` for a missing ref | pass |
| `api:acme/identity` is `apiConsumedBy` Initech's `tps-reports` | pass |
| `jun@acme.example` is one User, a member of Acme's and Globex's payments teams | pass |
| `getEntityFacets` | pass |
| `refreshEntity` (in-image connectors connected, so 200) | pass |
| `addLocation` is refused with 501 | pass |

## Found while building

| Finding | Change |
|---|---|
| axum 0.8's `/{*path}` does not match an empty remainder, so `/x/echo/` fell through to the UI | A route of its own for `/x/{name}/` |
| The surface served Seikika's own kinds (`Field`, `Rule`, `Scorecard`…) to Backstage clients | `kinds` config, Backstage's kinds by default |
| `catalog-client` fetches through `cross-fetch`, not the global `fetch`, so a dev-mode caller header must be added by wrapping that module | `sign-in.cjs` preload |
| A remote connector that is not connected answers a refresh with 409; the surface had reported it as 502 | 409 passes through as Backstage's `ConflictError` |
| `seikika serve --listen 127.0.0.1:0` logged port 0, not the bound port | The log names the bound address |
| `scripts/backstage-acceptance.sh` ran a stale `seikika-connector-assessments` from an earlier build, which rejected the new `surfaces` key | The script builds it too |

## Limits

- The Backstage install is the one `experiments/backstage-compat` set up from npm; CI runs the
  acceptance without `BACKSTAGE_NODE_PATH`, so the client and validators are checked by hand.
- The control (a real Backstage's own entities through the same validators) was run for the proof of
  concept on 2026-12-06 and not repeated here.
