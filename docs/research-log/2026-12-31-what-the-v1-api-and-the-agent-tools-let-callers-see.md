---
date: 2026-12-31
---

# What the v1 API and the agent tools let callers see

**Conclusion.** Callers can see much more than the reference says. Most of it is orderly enough to
promise. Eight behaviors are worth changing before 1.0, and one released fault kept the official
TypeScript client from connecting at all.

## What was run

| Subject | How |
|---|---|
| This checkout and the published v0.20.0 binary | The reference portal and a small portal with an action, over HTTP, with sensible and wrong input |
| MCP clients | Claude Code 2.1.358, the TypeScript SDK 1.12.0, 1.20.0 and 1.32.3, and the Python SDK 2.4.1 |
| All server tests | With each answer checked against the new OpenAPI file |

## What we found

1. **A new portal refused Claude Code.** `initialize` sent `null` for an unset title and unset
   instructions, and the TypeScript SDK rejects that. The Python SDK accepts it. v0.17.0, v0.19.0 and
   v0.20.0 have the same line. All clients connect after the fix.
2. **Hidden rules came out as made-up ones.** In `GET /v1/entities/{id}/view`, a caller who may not read
   the rules of a scorecard got three rules named `redacted`, `requires` and `visible_to`. No hidden
   value leaked. The strict schema found it, and now the marker is passed on.
3. **Lists were cut without a word.** The `search` tool gives 20 entities and `query` 200. Neither said
   that there are more, and neither took a cursor. Both do now.
4. **The server repeated any protocol version,** also `1999-01-01`. It now answers with one it speaks.
5. **`/v1` and `/v2/entities` answered with the portal's page and 200.** They now give a 404 problem.
6. **Unknown parameters are ignored.** `?kindd=Repository` returns the whole catalog. So is a misspelled
   tool argument, and `limit: "2"` becomes 20.
7. **Meaningless values are accepted.** `direction=sideways` means `both`. `level=platinum` finds nothing.
8. **An approval without `decision` approves.**
9. **Runs came in no order.** `GET /v1/runs` and `list_runs` said "newest last" and sorted by run ID, which
   is a hash. The portal's page sorted them again by itself. They now come oldest first.
10. **The reference was wrong about errors.** It said that a malformed body gives plain text.
    The specification listed six routes that don't exist.

## v0.20.0 against the file

89 answers of the published binary fit the file. The first comparison found one difference: `caller` in
`GET /v1/entities/{id}` is newer than v0.20.0, so the file doesn't call it always present. The refresh
answers are missing from the recording, because no connector ran.

## A client that others generate

A served portal's `/v1/openapi.json` passed the validator `@seriousme/openapi-schema-validator`.
`openapi-typescript` 7.13.0 turned it into types, and a program that uses them with `openapi-fetch`
0.17.0 compiled in TypeScript 5.9.3 with `--strict`. Against that portal it read a scorecard level and
previewed an action. A misspelled query parameter did not compile. The generator does not run with
TypeScript 7.1.2, and its package is in maintenance mode.

## What others learned

| Source | Lesson |
|---|---|
| AIP-180 | Code comes to depend on behavior that is neither supported nor documented. Paging added later, a new default and a changed format all break callers |
| AIP-158 | A page token must be opaque. Encoding a readable one is not enough |
| Kubernetes, KEP-2885 | Checks for unknown fields came late, so the default could only be a warning |
| Stripe's changelog, 2011-06-21 | The API began to refuse unknown parameters, to end silent mistakes. Read in a search summary only |
| MCP 2026-07-28 | Tools should be listed in a fixed order. Bad arguments are a tool error that the model can read |

## Not checked

- Only a TypeScript generator read the OpenAPI file, and the try is not part of CI.
- The sites of MCP, AIP and Stripe are blocked in cloud sessions. The first two were read in their
  repositories.

## Sources

- [AIP-180](https://github.com/aip-dev/google.aip.dev/blob/master/aip/general/0180.md),
  [AIP-158](https://github.com/aip-dev/google.aip.dev/blob/master/aip/general/0158.md)
- [KEP-2885](https://github.com/kubernetes/enhancements/tree/master/keps/sig-api-machinery/2885-server-side-unknown-field-validation)
- [MCP changelog](https://github.com/modelcontextprotocol/modelcontextprotocol/tree/main/docs/specification)
