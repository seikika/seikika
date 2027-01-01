---
title: HTTP API reference
description: Read entities, scorecards, and evidence through the portal's HTTP API.
sidebar:
  order: 2
---

The HTTP API reads the same catalog as the CLI and Model Context Protocol (MCP). If a field is missing from the response, check which identity made the request. The portal applies that caller's permissions to fields and scorecard details.

## Make a request

For a shared token-based portal, set `SEIKIKA_URL` to its HTTPS URL and load `SEIKIKA_TOKEN` from your secret store. Your operator [issues the token](/operators/access/#issue-a-personal-access-token). You cannot create one in the portal. It acts as you, so ask for the `read` scope and an expiry if your script only reads. The HTTP header is `Authorization: Bearer …`. Run this in Bash and substitute an entity ID from your catalog.

```bash
curl -fsS -H "Authorization: Bearer $SEIKIKA_TOKEN" \
  "$SEIKIKA_URL/v1/entities/repository:checkout-web/scorecards"
```

With [the fixture portal](/start/portal/) running, you can make the read on loopback with a fixture identity:

```bash
curl -fsS -H 'x-seikika-user: bob' \
  'http://127.0.0.1:8080/v1/entities/repository:checkout-web/scorecards'
```

In the fixture response, `scorecards.ownership.level` is `bronze`. The `snapshot` field identifies the catalog version used for the read. A caller can receive a level while rule details are replaced with a redaction marker.

## Common reads

All paths below use `GET`. Replace each path parameter with a URL-encoded value from your portal. In an entity ID, write each slash as `%2F`: `component:default/web` becomes `component:default%2Fweb`.

| Path | Result |
|---|---|
| `/v1/me` | The identity the portal uses for this caller |
| `/v1/entities?kind=Repository` | Visible entities. It returns 100 at a time unless you set `limit`, up to 1000. Use `q` for text search, or `filter` for a Common Expression Language (CEL) filter. Pass the returned `next_cursor` as `cursor` when there are more results, even if a page has few items. After HTTP 429 with the code `too-many-filters`, wait for `Retry-After` and send fewer filters at once. From 0.20, `/v1/search`, `/v1/docs`, documentation pages, tool panels, graphs, scorecards, campaigns, collections and the reads under `/v1/views/` can give the same answer. |
| `/v1/entities/{id}` | An entity and its field sources. Use `fields` to select a comma-separated field list. |
| `/v1/entities/{id}/view` | The entity as its page shows it. `location` says which file describes it, and each scorecard has its next step. |
| `/v1/entities/{id}/graph` | Related entities and edges. Use `relation`, `direction` (`in`, `out` or `both`) and `depth` (1 to 3) to narrow or widen it. |
| `/v1/search?q=payments` | Entities, documentation pages and API operations that match. Use `type` (`entity`, `page` or `operation`), `kind` or `entity` to narrow it. It returns 20 unless you set `limit`, up to 100. |
| `/v1/docs` | The entities that have documentation |
| `/v1/entities/{id}/docs` | The documents of one entity, each with its `path` |
| `/v1/entities/{id}/docs/{path}` | One document. Keep the slashes in this path as they are. For an API definition, `operation` selects one operation, such as `GET /payments/{id}`. |
| `/v1/entities/{id}/panels` | The [tool panels](/operators/tool-panels/) that an entity has, each with its `name` |
| `/v1/entities/{id}/panels/{panel}` | What the other tool says about the entity, such as builds or alerts. Read `sources` before you conclude anything from an empty `items`. Set `fresh=true` to ask the tool again. |
| `/v1/entities/{id}/scorecards` | Scorecard levels and visible rule results for one entity |
| `/v1/entities/{id}/explain?rule=ownership%2Fbranch-protected` | Evidence for one rule. Use `field` to explain a field instead. |
| `/v1/scorecards/{name}` | Results for one scorecard across visible entities |
| `/v1/campaigns/{name}` | Goals and progress for one campaign |
| `/v1/scorecards/{name}/history` | From release 0.21, on a portal with Postgres: how many visible entities were on each level, for each day. `days` sets how far back, 90 when it is left out. `rule` counts one rule’s outcomes, and `owner` counts only what that group or user owned then. |
| `/v1/campaigns/{name}/history` | From release 0.21, the same for a campaign: how many entities were in scope, and how many met the goal |
| `/v1/entities/{id}/history` | From release 0.21, the days on which the entity’s results changed, newest first |
| `/v1/audit` | In the Next edition, the [audit log](https://seikika.com/next/operators/audit-log/), for administrators and the groups that the portal names |

## What you can rely on

In the Next edition, every `/v1` answer names its audience in the `x-seikika-audience` header, and the portal describes its public operations in an OpenAPI 3.1 file. The file needs no sign-in:

```bash
curl -fsS "$SEIKIKA_URL/v1/openapi.json" -o seikika-api.json
```

| Audience | What it means for your program |
|---|---|
| `public` | Build on it. It gains optional parts and loses none within `/v1`. |
| `preview` | It can change in any release. |
| `portal`, `connector`, `federation` | It serves the portal's own pages, a connector or a parent portal. Use a public operation instead. |

To keep working across upgrades:

- Ignore members that you don't know. A member marked `x-seikika-promise: none` in the file can go.
- Accept new values, for example a new run `state`.
- Pass on entity IDs, snapshot IDs and cursors as you got them. Don't take them apart.
- Decide by `status` and `code`. The wording of `detail` changes.
- Check for `redacted: true` before you use a value. It stands where you may not read one.
- Check the spelling of your parameters. The portal ignores a name that it doesn't know, so `kindd=Repository` returns every kind.

Check [releases and upgrades](/start/versions/) before you move a portal to a new version.

## Action runs

| Request | Purpose |
|---|---|
| `GET /v1/actions?entity=ENTITY_ID` | List actions available on an entity. Use an ID like `portal:service` for a child. |
| `POST /v1/actions/{name}/previews` | Send `entity` and an `inputs` object. Review the returned effects, blockers, approvers, and `confirm_token`. |
| `POST /v1/actions/{name}/runs` | Send the same entity and inputs with the `confirm_token` to request the run. The token works once and expires after 10 minutes. A new run returns 202. |
| `GET /v1/runs/{id}` | Read the run record and state. |
| `GET /v1/runs?entity=ENTITY_ID` | List the runs you can see. Check it before you repeat a request whose result you do not know. |
| `POST /v1/runs/{id}/cancel` | Cancel a run. The requester and portal administrators can. |
| `POST /v1/runs/{id}/verify` | Check the run again for the expected result. |
| `POST /v1/runs/{id}/approvals` | Submit `decision` with `approve` or `reject` and an optional `note`. **Without `decision`, the portal records an approval.** This route requires an eligible person signed in through the portal's interactive authentication. |

Send `Content-Type: application/json` with each `POST`. In `curl` 7.82 or later, `--json` does that. This example previews the action from the [practice repository](/users/actions/#try-action-tests-without-changing-a-real-repository). In that directory, start it with `seikika serve .seikika --listen 127.0.0.1:8080`. It has no sign-in, so the request names a practice identity.

```bash
BODY='{"entity":"portal:minimal-repo","inputs":{"contact":"conduct@example.com"}}'
curl -sS -H 'x-seikika-user: ann' --json "$BODY" \
  http://127.0.0.1:8080/v1/actions/add-code-of-conduct/previews
```

On a shared portal, send your token in the `Authorization` header instead. Send the same body and the `confirm_token` to `/runs`. The token is null when the preview lists a blocker.

A preview request can return blockers. Review them before requesting a run. Read the run's `state` to tell whether it is waiting on an approval, a Git merge, or a workflow. The [action guide](/users/actions/) describes each state and how to follow it.

## Ask for new facts

| Request | Purpose |
|---|---|
| `POST /v1/entities/{id}/refresh` | Ask the entity's connectors to read it again. Returns 202 and a `commands` list with their IDs. |
| `GET /v1/commands/{id}?wait=30` | Wait up to that many seconds, 60 at most, for one command. Pass the returned `snapshot` as `min_snapshot` on your next read. |

## Compare a changed manifest

| Request | Purpose |
|---|---|
| `POST /v1/plans` | From release 0.21, for administrators: send `manifest`, a manifest with its includes resolved. Returns what it would change in the catalog as `plan`, and the version of the records as `input_version`. After HTTP 429 with the code `plan-running`, try again when the other plan is done. [`seikika plan --remote`](/operators/portal/#3-compare-against-the-running-portal) does this for you. |

## Snapshots and errors

Many catalog reads include an `x-seikika-snapshot` response header. For entity and entity scorecard reads, pass `min_snapshot` with a version or a full snapshot ID to wait for a catalog at least that recent. The server returns 503 with `snapshot-not-ready` if it cannot serve that version within its wait limit. Retry with backoff when the application still needs the update.

| Result | What to do |
|---|---|
| 400 with `bad-min-snapshot` | Use a numeric version or an ID in the form `version.hash`. |
| 401 with `unauthenticated` or `invalid-credentials` | Check how your operator expects clients to authenticate, then check the credential. |
| 403 with `insufficient-scope`, `forbidden` or `not-an-approver` | This credential may not do that. Read `detail` for the scope or permission. |
| 403 with `approval-needs-a-person` | Approve in the browser. An access token cannot. |
| 404 with `not-found` | Check the ID and your access. An entity you cannot see can return 404. |
| 409 with `preview-stale`, `token-expired` or `token-used` | Check whether the run exists, then preview again. |
| 409 with `blocked`, 422 with `invalid-inputs` or `not-offered` | Read `detail` for the blocker, the input or the target to correct. |
| 503 with `starting` or `snapshot-not-ready` | Check [readiness](/operators/deploy/#verify-the-rollout) and retry. |
| 503 with `connector-unavailable` | The action's connector is not connected yet, for example after a restart. Nothing was recorded. Retry the request. |

Most errors use `application/problem+json` and include a `code` and human-readable `detail`. Use the status and code for client logic. From 0.20, so do a malformed body, query value and content type. An older portal answers those with plain text, so check the response's `Content-Type` before you parse an error.
