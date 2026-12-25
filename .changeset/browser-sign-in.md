---
"seikika": minor
---

A shared portal can sign people in from the browser with an OpenID Connect provider, without an access proxy. Set `SEIKIKA_OIDC_CLIENT_ID` and `SEIKIKA_PUBLIC_URL` with `SEIKIKA_AUTH_MODE=oidc`. Sessions are kept on the server, so signing out ends them on every replica.

Action lists, action previews and entity refreshes no longer reveal the name or existence of an entity the caller may not see. `GET /v1/actions?entity=` now lists only that entity under `entities`. An action or a field write on a hidden entity is refused as if the entity did not exist. `GET /v1/commands/{id}` shows callers who are not administrators only the status, counts and snapshot.

`examples/backstage-permissions` moves a Backstage permission policy to an authorization model, with tests.
