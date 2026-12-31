# What the HTTP API and the agent tools promise

*Status:* Built, with open questions in [section 6](#6-open-questions). Decision
[D01MB50B40DMY7QKQSZZ0WWBJGE](../decisions/D01MB50B40DMY7QKQSZZ0WWBJGE.md).

Scripts, bots and agents read a portal through `/v1` and `/mcp`, and we can't edit them. This page
says what they can rely on, for the maintainers who change those answers. It is about the box: how
Seikika hands out what it knows. Callers read the
[API reference](../../npm/site/src/content/docs/users/api.md) instead.

## 1. Conclusion

One file is the contract:
[`openapi.json`](../../crates/seikika-model/api/openapi.json), in OpenAPI 3.1. A portal
serves it at `GET /v1/openapi.json`, takes each route's audience from it, and is tested against it.

| Question | Answer |
|---|---|
| Is this route for me? | Each `/v1` answer says so in `x-seikika-audience` |
| What may change? | A `public` operation gains optional parts and loses none |
| What did nobody promise? | Members marked `x-seikika-promise: none`, and the list in [section 3](#3-what-is-not-promised) |
| Who notices a break? | [Five checks](#5-how-a-break-is-caught) in the ordinary test run |

## 2. Who a route is for

| Audience | Routes | Promise |
|---|---|---|
| `public` | Entities, relations, history, documents, search, panels, workloads, scorecards, campaigns, collections, actions, runs, notifications, refreshes, `me`, `snapshot`, `plans` and `resync` | Additions only |
| `preview` | `/v1/audit`, `/v1/rebellion*`, `/v1/connectors`, writes to native fields | Can change in any release |
| `portal` | `/v1/views/*` except the report, `/v1/ops/derived` | None. The portal's pages and the server ship together |
| `connector` | `/v1/ingest`, a connector's commands and records | [Connector protocol](../../extensions/connectors/v1.md) |
| `federation` | `/v1/views/report` and its children | [Federation](./federation.md) |

A route without an audience fails a test, so nobody can add one without choosing. A program that needs
something from a `portal` route is a reason to add it to a public one.

[GraphQL reads](./graphql.md) are a `portal` route. The server runs only the operations it was built with, and
answers a failed one with HTTP 200, so they can't serve callers in general.

The MCP tools have no audience header. The answers of `assessment_brief` and the three
standard-decision tools are not promised. The others are public. A tool's structured result is the answer of a `/v1` read, so both share schemas.

## 3. What is not promised

- The wording of `detail`, of `title` in a problem, and of every Markdown text that a tool returns.
- The order of search results, and which entities an excerpt shows.
- The text inside a cursor, a snapshot ID, a run ID or a confirm token.
- How long an answer takes, and the sizes under the published limits.
- Values of an open list, such as a run's `state` or a search result's `type`. New ones can come.

A caller therefore ignores members it doesn't know and passes on IDs and cursors as it got them.

## 4. What callers can see today

Hyrum's Law says that callers come to depend on all of it. Each behavior has a record in the portal's
`observable-behavior` scorecard, with its stance and the test that fails when it changes.

| Behavior | Today | Stance |
|---|---|---|
| Order | By ID and code point for entities, members and results. Newest first for notifications and changes. Oldest first for runs | Promised, except runs |
| Page size | 100 of at most 1000 entities, 20 of at most 100 search results, 50 of at most 200 notifications | Promised |
| A page with few items | It can still have a next page | Promised |
| Scorecard and campaign results | All at once | Promised |
| A value the caller may not read | A marker with `redacted`, `requires` and `visible_to` | Promised |
| Hidden and missing entities | The same 404 | Promised |
| A filter that fails on an entity | The entity is left out without a word | Promised |
| Unknown parameters and meaningless values | Ignored, or an empty list | Open |
| Approval without `decision` | Approves | Open |
| Entity cursors | The last ID, in the open | Open |

## 5. How a break is caught

| Check | What it catches |
|---|---|
| Every answer in a debug build | An answer with an undocumented member, status or code becomes a 500 with the reason. All server tests therefore test the contract ([`contract.rs`](../../crates/seikika-api/src/contract.rs)) |
| Comparison with the last release | A removed route, member, code or tool, a new required input, a changed type or default ([`tests/contract.rs`](../../crates/seikika-serve/tests/contract.rs)). The release script renews the copy |
| Answers of 0.20.0 | The file describes what was published, and not only today's code. 89 recorded answers ([`tests/api.rs`](../../crates/seikika-model/tests/api.rs)) |
| Behavior tests | Order, sizes, limits and defaults ([`api_behaviors.rs`](../../crates/seikika-serve/tests/api_behaviors.rs)) |
| Made-up reads | Over 1,000 requests built from the file, with sensible and senseless values |

A release build skips the first check: a caller there is better served by the answer than by a 500.

**To change an answer,** edit the code and the file together. When the comparison fails, the change breaks
callers: keep the old member beside the new one, or bring the break to a maintainer as a decision.

## 6. Open questions

These break somebody or can't be added later without breaking, so a maintainer decides. The research behind them is in
[the log](../research-log/2026-12-31-what-the-v1-api-and-the-agent-tools-let-callers-see.md).

| Question | Today | Suggested before 1.0 |
|---|---|---|
| Unknown inputs | `?kindd=Repository` returns the whole catalog. An MCP tool ignores a misspelled argument | Refuse with 400 and name the input |
| Meaningless values | `direction=sideways` means `both`, `level=platinum` finds nothing | Refuse a value outside a closed list |
| Approval without `decision` | Approves | Require it. An empty body must not approve anything |
| Entity cursor | The last ID | Make it opaque, so it can hold more later |
| Limits | Collections refuse 5000, the others lower it | Refuse everywhere |
| Lists | `items`, `runs`, `notifications` or `entities`; `next_cursor` or `next`; two letter cases; three time formats | One shape for new routes now. Move old ones only with a `/v2` |
| One code, two meanings | `token-expired` is a sign-in (401) or a confirm token (409) | Give the confirm token its own code |
| Runs | All, oldest first | Pages, newest first |

Kubernetes shows what waiting costs. It added checks for unknown fields late, and had to make them a
warning by default because existing clients sent such fields.

## 7. Limits of this work

- The comparison can't judge meaning. A member that keeps its name and type and says something else passes.
- Portal kinds and fields belong to the operator. `seikika plan` shows what a manifest change removes.
- `outputSchema` is not sent with the tools. It would add the schemas to every agent's context, and some
  clients refuse a whole answer over one mismatch.
- The MCP revision of 2026-07-28 drops `initialize`. The server speaks 2024-11-05 to 2025-11-25.

## Sources

- [AIP-180, backwards compatibility](https://github.com/aip-dev/google.aip.dev/blob/master/aip/general/0180.md) and
  [AIP-158, pagination](https://github.com/aip-dev/google.aip.dev/blob/master/aip/general/0158.md)
- [KEP-2885, server-side unknown field validation](https://github.com/kubernetes/enhancements/tree/master/keps/sig-api-machinery/2885-server-side-unknown-field-validation)
- [MCP specification and changelog](https://github.com/modelcontextprotocol/modelcontextprotocol/tree/main/docs/specification)
- [RFC 9457, problem details](https://www.rfc-editor.org/rfc/rfc9457)
- [Hyrum's Law](https://www.hyrumslaw.com/)
