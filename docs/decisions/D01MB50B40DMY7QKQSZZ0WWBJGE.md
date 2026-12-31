---
id: D01MB50B40DMY7QKQSZZ0WWBJGE
decided: 2026-12-31T03:05:00Z
---

# Promise the public part of `/v1` and the MCP tools in one OpenAPI file

## Context and Problem Statement

Owner: group:maintainers. Programs we can't edit read `/v1` and call the MCP tools. The
[user SDLC](../design/user-sdlc.md) proposed "additive changes only", and nothing said which routes that
covers, wrote the answers down or noticed a break. Routes for our own pages looked the same as routes for
everybody.

## Considered Options

- **Prose in the API reference.** It had drifted from the code already: it described plain-text errors
  that the server no longer sends.
- **Generate the file from Rust types.** Most answers are built as JSON and depend on the caller, so the
  types don't exist. Generated files also change silently with the code, which is what we want to catch.
- **One written file that the server is checked against.** Chosen.

## Decision Outcome

`crates/seikika-model/api/openapi.json` is the contract. The portal serves it at
`GET /v1/openapi.json` without a sign-in, since it holds nothing about the portal.

1. Every `/v1` route has an audience: `public`, `preview`, `portal`, `connector` or `federation`. Each
   answer names it in `x-seikika-audience`. Only `public` carries a promise.
2. A public operation, a problem code, an MCP tool, its inputs and its structured result change only by
   addition. A removal, a new required input, a changed type, default or meaning needs a decision
   record first, and from 1.0 a new major version of the path.
3. A member marked `x-seikika-promise: none` is present and not promised. Message wording, Markdown,
   search ranking and the inside of IDs and cursors are never promised.
4. Callers ignore unknown members and accept new values of open lists.

## Consequences

- An undocumented member fails the tests that see it, so documenting it is part of adding it.
- The first comparison uses v0.21.0, and the recorded answers of v0.20.0 fit the file too.
- Eight changes that would break callers stay open in
  [the design](../design/api-contract.md#6-open-questions) until a maintainer chooses.

## Confirmation

`crates/seikika-serve/tests/contract.rs` compares the file with the routes, the codes, the tools and the
last release. `seikika_api::contract::layer` checks each answer in a debug build. Reopen this when a
public route needs a shape that the file can't express, or when a caller breaks although the checks passed.
