---
id: D01MAZPJZ4TSG3AFNNR2SN4EG5P
decided: 2026-12-29T01:24:50Z
---

# Keep the capabilities inside `seikika-serve`

## Context and Problem Statement

The owner asked whether Seikika has too many crates, and chose this on 2026-12-29. It is about the box. It replaces one
part of [the decision that measures the core from the server](D01MATQNM6BB5112H80MJMNYSZW.md): the crate `seikika-capabilities`.

That crate had one public function and one user, `seikika-serve`. Publishing it would take a permanent name on crates.io,
a trusted publisher and an upload with each release, and nobody could use it without `seikika-serve`.

## Considered Options

| Option | Why it lost or won |
|---|---|
| Private modules of `seikika-serve` | Chosen. The server crate still cannot reach them, and there is one name less to publish |
| Keep the crate | Its boundary to `seikika-serve` protected only the one line that lists the capabilities |
| Fold `seikika-serve` into `seikika-cli` too | The command line's tooling would count as the server's again |

## Decision Outcome

Documents, tool panels and workloads are private modules in `crates/seikika-serve/src/capabilities`. That module gives
`seikika-serve` one function, which lists them behind the `Capability` trait of `seikika-api`.

`seikika-api` cannot depend on them, because `seikika-serve` depends on it and Cargo refuses the cycle. The compiler
refuses a call from the rest of `seikika-serve` into one of them, because the modules are private.

The core is the crates that `seikika-serve` links, without that directory. The rest of the earlier decision stands.

## Consequences

- 45 crates instead of 46, and 39 published ones instead of 40.
- `seikika-serve` now names the capabilities' dependencies, such as the Markdown parser, as its own.
- What a portal answers does not change.

## Confirmation

`npm/site/scripts/architecture-data.mjs` fails when a core crate depends on `seikika-serve`, a connector, a surface or the
command line, and when a capability's module is no longer private.

Reopen this when a second program wants the capabilities, or an operator wants a server without them.
