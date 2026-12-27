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
| `package` | `builtin:<name>` runs `seikika-surface-<name>`, found in `SEIKIKA_CONNECTORS_DIR`, next to `seikika` or on `PATH`. Any other value is the path of an executable. A relative path starts at the directory where you run `seikika serve` |
| `config` | Passed to the program as JSON. Each surface documents its own keys |

Run `seikika validate` on the portal, then start the server. The server logs a line for each surface when it is ready:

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
| `503 surface-unavailable`, `Retry-After: 5` | The program has not started, has exited, or is restarting | Read the server log for the surface's name. A missing `builtin:` program means it is not installed next to `seikika` |
| `502 surface-error` | The program did not answer | Read the server log. The server logs the program's own errors under its name |
| `413` | The request body is over 1 MiB | Send a smaller request |

The server restarts a surface that exits, with increasing delays. To start the server without any surface, set `SEIKIKA_SURFACES=off`. Surface routes then answer `503`.

## Write a surface

A surface is any program that reads four variables, listens on a loopback port and prints one line within 15 seconds, such as `{"type":"ready","protocol":"v1","listen":"127.0.0.1:41234"}`. Print nothing else to standard output before it.

| Variable | Value |
| --- | --- |
| `SEIKIKA_SURFACE_PROTOCOL` | `v1` |
| `SEIKIKA_SURFACE_CONFIG` | The surface's `config`, as JSON |
| `SEIKIKA_SURFACE_KEY` | A key that the server sends with every request |
| `SEIKIKA_API_URL` | Where to read `/v1` |

**Refuse a request whose `seikika-surface-key` header differs from `SEIKIKA_SURFACE_KEY`.** Without this check, any program on the machine can call the surface. Read `/v1` with the request's own `authorization` header, which acts as the caller. The caller's ID is in `seikika-user`. The server removes `/x/<name>` from the path. The program does not get the portal's other environment variables, so pass each setting through `config`.

In Rust, the [`seikika-surface` crate](https://github.com/seikika/seikika/tree/main/crates/seikika-surface) does this and reads `/v1` as the caller. The [surfaces design](https://github.com/seikika/seikika/blob/main/docs/design/surfaces.md) describes the protocol and the request headers.

## Run your own backend as a surface

A surface can also be a small service of your own, such as the backend of a Backstage plugin that you are replacing. It gets any HTTP method and path under `/x/<name>/`, after the server has signed the caller in.

| In a Backstage backend plugin | In a surface |
| --- | --- |
| `httpRouter` | Listen on the loopback port in your ready line |
| `httpAuth`, `userInfo` | The `seikika-user` header, such as `user:ada@acme.example` |
| `catalogServiceRef` | Read `/v1` at `SEIKIKA_API_URL` as the caller |
| `database` | Bring your own. Pass its address in `config` as `${secret:NAME}`. Each instance of the portal starts its own copy of the program, so do not keep shared data in files |
| `permissions` | Decide in your program. An entity that `/v1` returns is one the caller may see |
| `scheduler`, `cache` | Nothing. Do it in your program |
| `logger` | Print to standard error. The lines appear in the server's log |

A surface cannot write to the catalog, run an action, or serve a page with scripts. The server removes the `Location` header, so redirects do not work. A request is limited to 1 MiB and an answer to 60 seconds. If you need any of these, run a separate service.
