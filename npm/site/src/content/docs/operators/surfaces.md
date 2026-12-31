---
title: Serve another product's API
description: Declare a surface so tools written for another product, such as a Backstage frontend, read your portal as each signed-in caller.
sidebar:
  order: 13
---

A **surface** answers another product's API from your portal. Tools written for that product then read Seikika without a change. A Backstage frontend or `@backstage/catalog-client`, for example, reads the portal through the [Backstage surface](/connectors/backstage/surface/). Each surface is its own program. `seikika serve` starts it and serves it under `/x/<name>/`. The core server contains no code for the other product's API.

This page is for operators who run `seikika serve`. Surfaces are available since 0.7. The release archives include `seikika-surface-backstage`. [Install it](/start/install/#install-a-connector) beside `seikika`.

## Declare a surface

Add a `surfaces` list to `seikika.yaml`:

```yaml
surfaces:
  - name: backstage            # served at /x/backstage/
    package: builtin:backstage # the program seikika-surface-backstage
    config: {origin: acme-group}
```

| Field | Meaning |
| --- | --- |
| `name` | The path segment under `/x/`. Names must be unique. `seikika validate` reports a repeated name as `xref.duplicate` |
| `package` | `builtin:<name>` runs `seikika-surface-<name>`, found in `SEIKIKA_CONNECTORS_DIR`, next to `seikika` or on `PATH`. Any other value is the path of an executable. From release 0.21, a relative path starts at the file that declares the surface. Up to 0.20 it starts at the directory where you run `seikika serve` |
| `config` | Passed to the program as JSON. Each surface documents its own keys |

Run `seikika validate` on the portal. It does not read a surface's `config`, because only the program knows its own keys. From release 0.21, `seikika connector test --all` starts each surface with its `config`, shows what the program says when it refuses it, and stops it again. It starts every connector that runs in the portal's image too.

Then start the server. The server logs a line for each surface when it is ready:

```text
surface listening at /x/backstage/ surface=backstage addr=127.0.0.1:40829
```

## How a request is answered

1. The server signs in the caller with the portal's own methods. A caller who has not signed in gets `401` and never reaches the surface.
2. The server gives the surface a credential for this request only. It reads `/v1` as the caller and can ask for a refresh, and the server revokes it when the response ends. The surface sees what the caller may see and cannot write to Seikika.
3. The caller's own token and cookies never reach the surface. The server removes any cookie the surface tries to set and sandboxes its answer, because the answer comes from the portal's origin.

A surface therefore needs no credentials of its own. Grant access through the portal's [authorization model](/operators/access/), and a surface follows it.

## When a surface does not answer

| Answer | Meaning | What to do |
| --- | --- | --- |
| `404 unknown-surface` | No surface has that name | Check `name` in the manifest and the path after `/x/` |
| `503 surface-unavailable`, `Retry-After: 5` | The program has not started, has exited, or is restarting | Read the server log for the surface's name. A missing `builtin:` program means it is not installed next to `seikika`. From release 0.21, `seikika doctor` checks each surface's program |
| `502 surface-error` | The program did not answer | Read the server log. The server logs the program's own errors under its name |
| `413` | The request body is over 1 MiB | Compress it, if the program unpacks it: the limit counts the bytes that are sent. From release 0.21, raise the surface's `maxRequestMiB`, up to 64 |

The server restarts a surface that exits, with increasing delays. To start the server without any surface, set `SEIKIKA_SURFACES=off`. Surface routes then answer `503`.

## Write a surface

A surface is any program that reads four variables, listens on a loopback port and prints one line within 15 seconds, such as `{"type":"ready","protocol":"v1","listen":"127.0.0.1:41234"}`. Print nothing else to standard output before it.

| Variable | Value |
| --- | --- |
| `SEIKIKA_SURFACE_PROTOCOL` | `v1` |
| `SEIKIKA_SURFACE_CONFIG` | The surface's `config`, as JSON |
| `SEIKIKA_SURFACE_KEY` | A key that the server sends with every request |
| `SEIKIKA_API_URL` | Where to read `/v1` |

**Refuse a request whose `seikika-surface-key` header differs from `SEIKIKA_SURFACE_KEY`.** Without this check, any program on the machine can call the surface. Read `/v1` with the request's own `authorization` header, which acts as the caller. The caller's ID is in `seikika-user`. If the caller used a limited token, `seikika-scope` has its scope, such as `read`: refuse to change your own data for it. To know whether the caller owns an entity, read `caller.seesOwnerFacet` in `GET /v1/entities/{id}`. For a team's own page, that needs [`can_view_details` on `type group`](/operators/access/#let-members-own-their-teams-page) in the policy. A member of a team counts as a member of its parent teams too, so check each team before you add up their data. The server removes `/x/<name>` from the path. The program does not get the portal's other environment variables, so pass each setting through `config`. For a password or token, write `${secret:NAME}` there and set `SEIKIKA_SECRET_NAME` for the server, or use a [secret manager](/operators/secrets/). A name without a value leaves its key out of `config`, and the log says so.

In Rust, the [`seikika-surface` crate](https://github.com/seikika/seikika/tree/main/crates/seikika-surface) does this and reads `/v1` as the caller. The [surfaces design](https://github.com/seikika/seikika/blob/main/docs/design/surfaces.md) describes the protocol and the request headers.

## Run your own backend as a surface

A surface can also be a small service of your own, such as the backend of a Backstage plugin that you are replacing. It gets any HTTP method and path under `/x/<name>/`, after the server has signed the caller in.

| In a Backstage backend plugin | In a surface |
| --- | --- |
| `httpRouter` | Listen on the loopback port in your ready line |
| `httpAuth`, `userInfo` | The `seikika-user` header, such as `user:ada@acme.example` |
| `catalogServiceRef` | Read `/v1` at `SEIKIKA_API_URL` as the caller |
| `database` | Bring your own. Pass its address in `config` as `${secret:NAME}`. Each instance of the portal starts its own copy of the program, so do not keep shared data in files |
| `permissions` | Decide in your program. An entity that `/v1` returns is one the caller may see, and its `caller.seesOwnerFacet` is `true` for its owners and portal admins |
| `notifications` | Declare a `remote` connector with `notify: true`, pass its token in `config`, and post with it to `/v1/ingest`. [Send a message](/operators/notifications/#send-a-message) |
| `scheduler`, `cache` | Nothing. Do it in your program |
| `logger` | Print to standard error. The lines appear in the server's log |

### A complete surface

This Node program keeps notes about entities. Only an entity's owners and portal admins read or add them. Save it as `/srv/portal/notes.mjs` and run `chmod +x` on it.

```js
#!/usr/bin/env node
import { createServer } from "node:http";
import { timingSafeEqual } from "node:crypto";

const key = Buffer.from(process.env.SEIKIKA_SURFACE_KEY);
const notes = new Map(); // Use a database: each instance of the portal runs its own copy.

const server = createServer(async (request, response) => {
  const answer = (status, body) => response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));
  const { authorization, "seikika-surface-key": given = "", "seikika-scope": scope } = request.headers;
  if (given.length !== key.length || !timingSafeEqual(Buffer.from(given), key)) return answer(403, {});
  const id = decodeURIComponent(request.url.split("/entities/")[1] ?? "");
  const entity = await fetch(`${process.env.SEIKIKA_API_URL}/v1/entities/${encodeURIComponent(id)}`, { headers: { authorization } });
  if (!entity.ok) return answer(entity.status, {});
  if (!(await entity.json()).caller.seesOwnerFacet) return answer(403, {});
  if (request.method === "POST") {
    if (scope) return answer(403, {}); // a token that is limited, such as to reading
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const note = Buffer.concat(chunks).toString().trim();
    if (note) notes.set(id, [...(notes.get(id) ?? []), note]);
  }
  answer(200, { notes: notes.get(id) ?? [] });
});
server.listen(0, "127.0.0.1", () => {
  console.log(JSON.stringify({ type: "ready", protocol: "v1", listen: `127.0.0.1:${server.address().port}` }));
});
```

```yaml
surfaces:
  - name: notes
    package: /srv/portal/notes.mjs # an executable file, by its absolute path
```

A [card on the entity's page](/authors/portal-components/#read-from-your-own-backend) can show them.

### Accept data from CI

A CI job calls a surface with a token of its own. In the shell where you [issue tokens](/operators/access/#issue-a-personal-access-token), run:

```sh
seikika token create --user ci-coverage --label "Coverage reports" --scope read --expires-in 90d
```

The program gets `seikika-user: user:ci-coverage`. List the users that may write in the surface's `config` and refuse everyone else. For a user on that list you can accept the `read` scope, because the list is the limit.

A coverage report is often larger than a request may be. Compress it with `gzip`: the server passes the body on as it is. In your program, limit the size after unpacking.

### What a surface cannot do

A surface cannot write to the catalog, run an action, or serve a page with scripts. The server removes the `Location` header, so redirects do not work. A request is limited to 1 MiB, unless the surface sets `maxRequestMiB`, and an answer to 60 seconds. If you need any of these, run a separate service.
