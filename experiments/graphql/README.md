# GraphQL reads in the signed-in portal

The embedded UI uses [registered GraphQL operations](../../docs/design/graphql.md) for catalog
reads. The portal and server ship together. External clients can keep using the REST paths. The signed-in handlers choose a document in
[documents.rs](../../crates/seikika-api/src/graphql/documents.rs), pass request values as
variables and unwrap the field aliased to `result`. This runs in the same process as the handler.
Parsed documents are shared. Responses and permissions are per request.

## Deploy the portal

Keep the embedded UI and API on the same release. Allow authenticated JSON POSTs to
`/v1/graphql` through the reverse proxy, with the same cookie, CSRF and identity headers
as the existing portal. Keep shared caching off for that path. Use the default build
and the production authentication mode. The portal only needs registered operations.

For a rolling deployment, route the new UI to replicas that already support the endpoint.
Check a signed-in entity page and a scoped search before sending the rest of the traffic.
Watch request latency, refusals, and errors inside HTTP 200 batch responses. If either
page fails, switch traffic back to the previous UI and server together. No data migration
is required. REST clients can still request `/v1/views/entity/{id}?view=tools` for the
compact controls, or omit the parameter for the full entity page.

## Monitor the rollout

With Prometheus enabled, compare `seikika_http_request_seconds` on the REST routes and
`/v1/graphql` before and after rollout. HTTP status covers whole-request failures such
as a rejected batch, a sign-in failure or an oversized body. A successful HTTP response
can still contain individual errors. To see those, group completed operations by outcome.

```promql
sum by (operation, outcome) (rate(seikika_graphql_operations_total[5m]))
```

An operation that returned data without errors counts as `ok`, including a null result.
A missing resource counts as `not_found`. For example, a portal without PostgreSQL returns
404 for entity history. Other 4xx responses count as `client_error`, service failures as
`server_error`, and GraphQL errors without an HTTP status as `graphql_error`. Investigate
sustained new errors by operation before expanding the rollout. Only the final answer
counts when a publication causes an internal retry. Labels exclude variables, identities
and ad hoc queries. The counter excludes REST and requests rejected before execution.

## Try it

Build the workspace UI with `pnpm build` before building the CLI. With OpenFGA available locally,
start the reference portal from the repository root.

```sh
cargo build --locked -p seikika-cli --bin seikika
SEIKIKA_CONNECTORS=off target/debug/seikika serve examples/reference-portal --fixtures --listen 127.0.0.1:3197
```

Open `http://127.0.0.1:3197/?as=dave#entity/repository%3Apayments-api` and inspect the
POST containing `EntityTools`, or use the fixture's development authentication directly.

```sh
curl -sS http://127.0.0.1:3197/v1/graphql \
  -H 'Content-Type: application/json' -H 'x-seikika-user: dave' \
  -d '{"operationName":"EntityTools","variables":{"id":"repository:payments-api","rated":true}}'
```

The portal sends only operation names and variables. For the entity page, the server selects
refresh permission, action offers, connector freshness, restricted scorecard markers and,
when rated, the existence of a visible standard assignment. The full decisions list is
requested when the reader opens that tab. The original REST entity page still includes
fixes, relations and scorecards. Search, radar and home skip unselected fields too.

Only a CLI compiled with `--features seikika-api/graphql-poc` **and** running in dev auth
mode accepts query text. Try the following JSON body with the same headers on that build.

```json
{"query":"query($id:String!){entity(id:$id){kind actions{name allowed}} graph(id:$id){nodes{id} edges{relation to}}}","variables":{"id":"repository:payments-api"}}
```

## Automatic client batching

Components continue to call `usePortalQuery` independently. The [transport](../../npm/ui/src/graphql-batch.ts)
collects compatible operations from one portal client until the next microtask. A single
operation keeps its original JSON shape. A group travels as an array to the same endpoint.
For example, these two reads can come from different components.

```json
[
  {"operationName":"EntityTools","variables":{"id":"repository:payments-api","rated":true}},
  {"operationName":"EntityHistory","variables":{"id":"repository:payments-api"}}
]
```

The server uses async-graphql's ordered batch executor. It authenticates once per attempt
and shares a publication and a scheduling permit. Each result has its own data or errors.
A missing history can return `errors[0].extensions.status` of 404 while tools still succeed.
The browser keeps each response slot even if a component unmounts during the fetch.
It aborts the shared request once every component in the group has cancelled.

The transport follows the HTTP batching pattern of Apollo's BatchHttpLink. The existing
fetch client already signs requests, checks the session and retries publication handovers.
Keeping the queue there avoids adding a GraphQL client dependency or changing component
queries. No client document parsing, query generation or response caching is needed.

- Only `PortalStatus`, `PortalUnread`, `PortalHome`, `EntityTools`, `Ownership` and
  `EntityHistory` participate. At most five distinct names fit in one batch. A repeated
  name starts another group. The server enforces the limits even with dev auth.
- Custom fetch options, interactive search, writes and arbitrary query text bypass the
  queue. The 8 KiB request limit applies to the entire encoded array.
- The slowest member determines when a group returns. A network failure affects the
  whole group. Keep latency-sensitive operations separate. Batching saves HTTP requests
  and leaves the individual resolver work in place.

Run `node --test npm/ui/scripts/graphql-batch.test.mjs` for the transport
tests and `cargo test -p seikika-api --test restricted_catalog graphql::` with OpenFGA
available for the server checks. The probe below measures individual HTTP calls. To
inspect batching, use the portal in a browser and count requests under `/v1/`.

## Boundaries

- The schema has queries only. Production rejects client documents. The request limit is
  8 KiB, the depth limit is 5 and the complexity limit is 64. Introspection is disabled.
  The normal session CSRF proof is required for POST. Report-scoped tokens remain confined
  to the two report GET routes.
- Each catalog query uses the same caller and publication, with a retry across permission
  changes. GraphQL returns an invisible or missing entity as null. REST keeps its 404.
  GraphQL validation failures have an errors array. Single-operation service failures keep
  the HTTP problem and status. The snapshot header and private cache policy apply to
  successful catalog reads.
- Run history, settings, identity and connector status can be read before publication.
  Action listing retains its separate federation refresh and guard. Report reads retain
  conditional GET. Public projections, independent capability plugins, connector protocols,
  long polling, writes, authentication, health, HTML and MCP keep their own transports.
- Dynamic manifest fields, redaction markers and several complete projections such as
  reports are JSON scalars. Selecting one of these requests the whole value. This experiment
  does not implement the design's manifest-generated types or build-time cost analysis.

## Reproduce the comparison

Build release CLIs with the same toolchain, locked dependencies and their respective UI
bundles at `8fd5261f` and this checkout. Start each as above on ports 3196 and 3197, using
separate empty `SEIKIKA_STATE_DIR` paths. Wait for both `/readyz` responses to succeed.

```sh
node experiments/graphql/probe.mjs controls
node experiments/graphql/probe.mjs http://127.0.0.1:3196 http://127.0.0.1:3197
node experiments/graphql/verify.mjs http://127.0.0.1:3196 http://127.0.0.1:3197
```

The probe compares parsed responses after normalizing snapshot IDs, checks each server's
snapshot stays fixed, and records all elapsed times. It compares the two former parallel
requests with one named operation. Sizes count uncompressed response bodies. The POST body
is recorded separately. The other cases use identical REST URLs. Timings include local
HTTP and reading the response body, excluding JSON parsing. See [the protocol](proposals.json).

The separate compatibility check compares 48 paths for three users. It checks statuses,
parsed JSON, existing snapshot headers and conditional report reads. After the first trial
showed differences in server instance IDs, report publication epochs and recompute timings,
the check records those differences and compares the rest exactly.
