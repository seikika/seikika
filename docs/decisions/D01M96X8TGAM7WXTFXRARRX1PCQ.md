---
id: D01M96X8TGAM7WXTFXRARRX1PCQ
decided: 2026-12-07T09:00:00Z
---

# Another product's API is a surface: a supervised process behind `/x/<name>/`, reading `/v1` as the caller

## Decision Outcome

**An API that makes Seikika answer like another product, such as Backstage's Catalog REST API, is
a surface: a separate program the manifest declares under `surfaces:`, which `seikika serve`
starts, supervises and puts behind `/x/<name>/`. Core authenticates each request, hands the
surface a credential that reads `/v1` as that caller for that request only, and knows nothing of
the product.** This resolves §9.2 of [backstage-compatibility.md](../design/backstage-compatibility.md)
against a route in core, and amends item 4 of D01M96M10XSZJYC4C76G674BR14: the read-only Catalog
API is the `backstage` surface. Design: [surfaces.md](../design/surfaces.md).

1. **Out of process, over HTTP.** A surface is any executable that serves HTTP on a loopback port
   it reports on stdout. Core supervises it as it does an in-image connector: a cleared
   environment, the same confinement, restart with backoff. A crash or a slow surface takes down
   its own routes, not the portal.
2. **Core routes and authenticates; the surface translates.** A request to `/x/<name>/<path>` is
   authenticated by core's own methods. The surface gets `<path>`, the caller's `user:` id, and a
   bearer token that core mints for that request and forgets when its response ends. The token is
   limited to reading `/v1` and asking for a refresh, so a surface sees and does no more than its
   caller. The caller's own credentials and cookies never reach it, which keeps "no credential
   travels" (D01M93GXHGQVMN7Q3B32YEERTHZ). A per-process key in the environment lets a surface
   refuse anything that did not come through core.
3. **`/v1` is the only contract between them.** A surface reads the public, versioned API, so a
   change inside core cannot break it, and it works the same against a remote portal. The one
   addition is generic: `GET /v1/entities?include=relations`, so a surface builds a catalog
   view from pages instead of one request per entity.
4. **First-party surfaces ship as `seikika-surface-<name>`** beside the connectors (D90), and
   `package: builtin:<name>` names one. A path names any other executable, in any language.

## Considered Options

Rejected:

- **A route in core.** Each product's vocabulary, filter grammar and quirks would become core's
  to keep, and Port is likely next.
- **A Rust plugin loaded in process (dylib or C FFI).** Rust has no stable ABI, so a plugin is
  built against one core build; a fault in it is a fault in the server; and it would reach
  core's internals, which is the coupling that makes Backstage's plugin APIs break (54 breaking
  entries in 10 extension packages since 2024-12-01).
- **A WASM component now.** It is the sandbox to aim for (D24, D90 put WASM after executables),
  but it adds a component runtime to the sprawl budget (D45). The contract
  above is plain HTTP in and `/v1` out, so a WASM host can serve the same surface later without a
  change to it.
- **Forwarding the caller's credentials** (the proof of concept). It works, but it hands every
  surface a credential that outlives the request and reaches beyond `/v1`.

## Pros and Cons of the Options

Port fits this shape with one generic addition, decided when a Port surface is built: its clients
get a token from `POST /v1/auth/access_token` and decode it as a JWT to read its expiry
(port-ocean 0.66.0, `clients/port/authentication.py`), so core would issue a short-lived token
that a surface can return from such a route.
