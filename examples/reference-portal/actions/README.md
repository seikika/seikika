# The `github` connector's actions (specification)

`install-approved-app` and `remove-app` are carried out by the portal's `github` connector, the
same process that reads repositories and app installations (`executor: {type: connector,
connector: github}`). It lists both actions in its registration's `capabilities.actions` and gets
`preview` and `run` as commands on the connector protocol
([`crates/seikika-model/schema/connector-messages.schema.json`](../../../crates/seikika-model/schema/connector-messages.schema.json);
a full conversation is in [`protocol/install-approved-app.ndjson`](../protocol/install-approved-app.ndjson)).
The app's private key is in the connector's config only, so one process holds it. This spec is what
the connector must do.

## Behaviour

| Command | Behaviour |
|---|---|
| `preview` | Read-only. Use `related.installation[0]` (resolved by Seikika from the catalog). Read the app's current permissions with `GET /apps/{app_slug}`. Return one `grant` effect (installation → repository, with permissions). Warn if the app's permissions differ from `policy.approvedApps[app].permissions`. Block if no installation exists in the org, or if the app holds `administration`, `organization_administration` or `repository_creation` write permissions (owner-only, see the GitHub Apps example §2.3). Return `{installation_id, repository_id}` as the `plan` |
| `run` | `PUT /user/installations/{installation_id}/repositories/{repository_id}` (install) or `DELETE` (remove), API version `2026-03-10`, with the user token the connector keeps for `identity.principal` in its own token store (no credential arrives on the wire). Take the ids from `plan`. Must not exceed `confirmed_effects`. Treat "already added/removed" as success, and a repeated `run_id` as the same run. Report the installation as it now is with a `record`. Map 403 → `forbidden`, 404 → `not_found`, 422 → `invalid` (all final), and 5xx and secondary rate limits → `retryable`; Seikika delivers the run again only because both actions are annotated `idempotent` |
| `refresh` | The connector's ordinary installation refresh, by external id or by `app` selector. Seikika asks for it at verification priority after the run, and the action's postcondition is checked against what it returns |
| `cancel` | Before the API call: stop, and complete the run `cancelled`. After: report the real outcome |

Endpoints are from GitHub's REST OpenAPI description (`github/rest-api-description` at `c9c95fe`):
the add/remove operations are `apps/add-repo-to-installation-for-authenticated-user` and
`apps/remove-repo-from-installation-for-authenticated-user`, both marked usable by GitHub Apps. The
description at that commit doesn't yet mention the `installation_repositories` permission from the
13 Oct 2026 changelog, so which token types work is still verified in the sandbox spike (Q8).

## Tests (G2)

- `seikika connector test` with the action cards: the preview reports no records, an unknown action
  fails, a repeated `run_id` does not act twice.
- Recorded cassettes for each status above; preview snapshot tests; a run whose `plan` names ids
  that a fresh read no longer finds must fail before calling GitHub.
- Sandbox-org integration test in CI against a real test app.
