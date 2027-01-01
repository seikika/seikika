# Surfaces: Other Products' APIs, Served Beside Core and Read Through `/v1`

*Status: built (D01M96X8TGAM7WXTFXRARRX1PCQ). Core supervises and proxies surfaces
(`crates/seikika-api/src/surfaces.rs`), the SDK is `crates/seikika-surface`, and the first
surface, `seikika-surface-backstage`, answers Backstage's Catalog REST API; CI checks both
(`crates/seikika-surface/tests/proxy.rs`, `scripts/backstage-acceptance.sh`). This document is
about the box (carrying, running and authenticating an extension) and describes the Backstage
and Port surfaces, which run against a portal ([seikika-and-tools.md](./seikika-and-tools.md)).
It serves the operator SDLC (declare a surface in the manifest) and the user SDLC (apps written
for another product read a Seikika portal). It resolves §9.2 of
[backstage-compatibility.md](./backstage-compatibility.md).*

---

## 1. Conclusion

A surface is another product's API, answered from a Seikika portal by a separate program that
`seikika serve` starts, supervises and mounts at `/x/<name>/`. Core authenticates each request and
hands the surface a credential that reads `/v1` as that caller, for that request only. The surface
translates; core never learns the product's vocabulary.

| Question | Answer |
|---|---|
| Where does Backstage's Catalog API live? | In `seikika-surface-backstage`, a binary beside the connectors, not in core |
| How does it extend core? | Out of process, over loopback HTTP, under the same supervision as an in-image connector |
| What may a surface see? | What its caller may see: a per-request credential limited to reading `/v1` and asking for a refresh |
| What is the contract between them? | `/v1`, the public versioned API, plus one generic addition: `GET /v1/entities?include=relations` |
| Does it hold for Port? | Yes. A mount can enable the short-lived machine-token exchange in §6. |
| Is it proven? | Backstage's own `@backstage/catalog-client` and entity validators read the three-company example through it: 11 of 11 claims (§5) |

## 2. Options

The user's direction was to keep Backstage out of core: "Backstage is first, but Port might follow
with similar compatibility." Four ways to extend core were weighed:

| Option | Isolation | Contract | Cost | Verdict |
|---|---|---|---|---|
| A route in core | None | Core's internals | Each product's grammar, quirks and releases become core's to keep | Rejected |
| A Rust plugin loaded in process (dylib or C FFI) | None: a fault is the server's | Core's internal types, at one compiler version: Rust has no stable ABI | Every core release rebuilds every plugin | Rejected: it is the coupling that broke Backstage's plugin APIs 54 times in two years ([backstage-compatibility.md §2](./backstage-compatibility.md)) |
| A WASM component | Strong | An HTTP request in, `/v1` out | A component runtime added to the sprawl budget (D45), and D90 puts WASM after executables | Later host for the same contract |
| A supervised process over HTTP | A process, with the connectors' confinement | Plain HTTP in, `/v1` out | One loopback hop per request | **Chosen** |

The chosen contract is the WASM one carried by a process: a request in, `/v1` reads out. A WASM
host can run the same surface later without changing it.

## 3. The protocol

### 3.1 Declaring and starting

```yaml
surfaces:
  - name: backstage          # mounted at /x/backstage/
    package: builtin:backstage
    config: {origin: acme-group}
```

`package` resolves as a connector's does (D90): `builtin:<name>` is `seikika-surface-<name>` in
`SEIKIKA_CONNECTORS_DIR`, beside `seikika` or on `PATH`; a `github:` artifact is installed; any
other value is a path to an executable in any language, from the file that declares the surface when
it is relative. Names are unique (`xref.duplicate`).

`seikika serve` starts each surface with a cleared environment, the connectors' confinement and
four variables:

| Variable | Value |
|---|---|
| `SEIKIKA_SURFACE_PROTOCOL` | `v1` |
| `SEIKIKA_SURFACE_CONFIG` | The surface's `config`, as JSON |
| `SEIKIKA_SURFACE_KEY` | 64 hex digits, new for each start, that core sends with every request |
| `SEIKIKA_API_URL` | Where to read `/v1` |

The surface binds a loopback port and prints one line on stdout within 15 seconds:
`{"type":"ready","protocol":"v1","listen":"127.0.0.1:<port>"}`. A non-loopback address, port 0,
another protocol or silence fails the start. Core keeps at most 64 KiB of each line a surface
prints, so a line that never ends cannot grow core's memory. A surface that exits is restarted with the connectors'
backoff; meanwhile its routes answer 503 `surface-unavailable` with `Retry-After: 5`.
`SEIKIKA_SURFACES=off` starts none.

### 3.2 Each request

A request to `/x/<name>/<path>` is handled by core:

1. **Authenticate** the caller with the server's own sign-in methods. An unknown caller gets 401
   and never reaches the surface; an unknown surface is 404.
2. **Mint a surface credential**: `tbs_` plus 64 random hex digits, bound to the caller's `user:`
   id, the `read` scope and a 90-second ceiling (the request timeout and a margin). It is revoked when the response body ends or is
   dropped, whichever comes first.
3. **Forward** `<path>` and the query with the surface key in `seikika-surface-key`, the caller in
   `seikika-user`, the mount in `x-forwarded-prefix` and `Authorization: Bearer tbs_…`.
   When the caller's token is limited, `seikika-scope` names its scope, such as `read` (D01MATS2NYFCHPM0EMMPC1A7NGC).
   A surface that keeps data of its own decides with it whether the caller may change that. Core drops
   the caller's `authorization`, `cookie`, identity-proxy assertions, `x-seikika-user`,
   `x-seikika-connector` and hop-by-hop headers, and replaces the surface headers if the
   caller sent them. Bodies are limited to `maxRequestMiB`, 1 MiB unless the manifest sets it (413), and a compressed body passes as it is sent; a request times out after
   60 seconds.
4. **Return** the answer with `content-security-policy: sandbox; default-src 'none'` and
   `x-content-type-options: nosniff`, because it is served from the portal's origin. Only headers
   that describe the content and its caching pass (`content-type`, `etag`, `cache-control`, `link`,
   `retry-after` and the like), and a product's own `x-` headers other than `x-seikika-*`; nothing
   that acts on the browser does: cookies, CORS grants, `clear-site-data`, redirects or transport
   policy. A surface that cannot be reached is 502 `surface-error`.

A path whose mount is spelled with escapes (`/x/ec%68o/…`) is 404, never forwarded to the
surface's root.

The `read` scope allows `GET` and `HEAD` on `/v1/*`, except connector commands and the audit log, `POST
/v1/entities/{id}/refresh`, and the agent tools at `/mcp` that make only such requests (D01MB58295BPXZM7VFXMFGMVHPY). Everything else is 403 `insufficient-scope`, so a surface cannot ingest,
run an action, mint tokens or read `/x/*`. A personal access token with the `read` scope may also call
`/x/*` with any method: the surface acts for it with a credential of the same scope, so it still
changes nothing in the portal, and a program that reads needs no wider token. To show something to an
entity's owners only, a surface reads `caller.seesOwnerFacet` in `GET /v1/entities/{id}` with its credential. Core accepts the credential in every sign-in mode, dev
included, and resolves it to the caller's `user:` id directly.

### 3.3 What crosses the boundary, by test

| Property | Test |
|---|---|
| The surface gets the path, query, prefix, config, the caller as core knows them, and a credential that reads `/v1/me` as the caller and cannot write | `a_surface_gets_the_request_and_a_credential_that_reads_as_the_caller` |
| The credential stops working when the answer ends | `the_credential_ends_with_the_answer` |
| An unauthenticated or forged caller never reaches the surface | `a_caller_core_does_not_know_never_reaches_the_surface` |
| An answer cannot set cookies, grant CORS, clear site data or run script on the portal's origin | `an_answer_cannot_run_script_or_set_cookies_on_the_portal` |
| The credential reaches no surface, the one it was minted for included | `a_surface_gets_the_request_and_a_credential_that_reads_as_the_caller` |
| A token with the `read` scope may use a surface, and one with `report:read` may not | `a_token_that_only_reads_may_use_a_surface` |
| Unknown and stopped surfaces say so | `an_unknown_or_stopped_surface_says_so` |
| A body over the surface's limit is refused | `a_body_is_forwarded_up_to_its_limit` |
| A credential cannot be guessed or reused by another server | `a_surface_credential_cannot_be_guessed_or_reused_across_authenticators` |
| `include=relations`, `GET /v1/entities/{id}`, its `graph` and `/v1/views/entity/{id}` name only entities the caller may view | `listed_relations_name_only_what_the_caller_may_view` |
| A relation read from a field the caller may not see is not listed | `a_relation_read_from_a_hidden_field_is_not_listed` |

### 3.4 `include=relations`

A catalog view needs every entity's relations. Reading `/v1/entities/{id}` per entity, as the
proof of concept did, costs one request per entity per caller. `GET /v1/entities?include=relations`
adds `inbound` and `outbound` (relation → ids) to each listed item in one pass over the snapshot's
edges. A relation is kept only when the caller may view the entity at its other end and, for a
relation read from a field of its source (a `ref` field, or `ownedBy` from `ownership`), that
field's facet. `GET /v1/entities/{id}`, its `graph` and `/v1/views/entity/{id}` filter their
relations the same way. It is generic: any
client can use it.

## 4. The Backstage surface

`seikika-surface-backstage` builds a caller's catalog from `/v1/entities?include=relations` pages,
keeps it per caller while the snapshot is unchanged (`maxAge`, default 30 seconds), and answers
Backstage's read endpoints over it. Its README lists the endpoints and the envelope rules. The
choices that a route in core would have made are its own:

- **Kinds.** By default it serves Backstage's own kinds. A portal's other kinds, and Seikika's own
  (`Field`, `Rule`, `Scorecard`…), would appear in a Backstage frontend as noise; `kinds: "*"`
  serves them.
- **Names.** Backstage's names allow fewer characters than Seikika ids. Ids that
  sanitize to the same ref each get a hash suffix, and the ref without one names nobody. Clients
  store refs, so none passes from one entity to another that is added.
- **Relations.** Built once for the whole view, from each entity's outbound edges and its id-valued
  fields, with Backstage's types both ways; only entities in the caller's view are related.
- **Filters.** Backstage's search table: every scalar under its dotted path, lowercased, so a filter
  on `metadata.annotations.seikika.com/id` works as it does in Backstage.

## 5. Evidence

`scripts/backstage-acceptance.sh` serves `examples/backstage-federation`, whose connectors read
three stand-in Backstage deployments live, and reads the merged catalog back through the surface:
the 19 entities are the live ones, Initech's component consumes Acme's API through the alias, an
unauthenticated read is 401 and a write is 501. With `BACKSTAGE_NODE_PATH` it runs
`experiments/backstage-compat/compat-api/check.cjs` with `@backstage/catalog-client` 1.16.4 and
`@backstage/catalog-model` 1.10.3. On 2026-12-07 all 11 claims held: every entity passes
Backstage's entity policies and kind validators; `getEntityByRef`, filters, a `relations.ownedBy`
filter, cursor paging in order, `getEntitiesByRefs` with a gap, `apiConsumedBy` across companies, a
person merged from two deployments, facets, `refreshEntity` and a refused `addLocation`
([research log](../research-log/2026-12-07-surfaces-and-the-backstage-catalog-api.md)).

## 6. Port

Port's machine clients send `clientId` and `clientSecret` to their access-token route. Ocean reads
the `exp` claim from the returned JWT. A surface may configure `tokenExchange` on its mount, with
a path, client ID, client secret reference, signing key reference, and Seikika user. Core handles
the exchange before forwarding requests. The five-minute JWT is scoped to that portal and mount.
Core validates it only in the surface proxy, then delegates reads through the same per-request
credential as it does for a signed-in user. Core retains both secrets and never sends them to
the surface process. Rotate a secret to invalidate existing tokens on the replicas that receive
the new configuration. [Port configuration](../../crates/seikika-surface-port/README.md) ·
[Port design](port-compatibility.md)

## 7. Limits

- **One hop.** Each request crosses loopback twice (core → surface → `/v1`). The Backstage surface
  amortizes this by caching the caller's catalog; a surface that does not cache pays it per request.
- **Revocation waits for `maxAge`.** A caller's catalog is reused until the snapshot changes or
  `maxAge` passes, and a permission change does not change the snapshot. A caller who loses access
  to an entity can see it through the Backstage surface for up to `maxAge` (30 seconds by default);
  a caller who loses sign-in is refused at once, because core authenticates every request.
- **Memory per caller.** The Backstage surface keeps up to 64 callers' catalogs. A portal with very
  many entities and callers would want a shared, permission-filtered index instead.
- **No writes.** A surface cannot write through `/v1`. A product API whose clients must write
  (Backstage's `locations`) answers 501 until a decision gives surfaces a write scope.
- **No WASM yet.** Surfaces are processes; the contract allows a WASM host later (D24, D90).

## Sources

- Backstage packages read with `npm pack` on 2026-12-06: `@backstage/catalog-client` 1.16.4 and
  `@backstage/catalog-model` 1.10.3 (the client and validators in §5), and
  `@backstage/plugin-catalog-backend` 4.0.6, whose `dist/schema/openapi` defines the endpoints
  in §4.
- port-ocean 0.66.0, `port_ocean/clients/port/authentication.py`, read from the package on PyPI
  (§6).
- axum 0.8 routing: a `/{*path}` route does not match an empty remainder, so `/x/{name}/` has a
  route of its own (found in testing).
