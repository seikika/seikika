---
id: catalog-files
title: Set up a portal over existing catalog files
description: Run a Backstage app over the catalog-info.yaml files in your repositories, including groups and users, with an API token and PostgreSQL.
---

If your repositories hold `catalog-info.yaml` files, a new Backstage app can serve them, including groups and users. This page takes you from an empty directory to an app that runs in the background, keeps its catalog in PostgreSQL, answers API requests that carry a token, and picks up edits by itself.

## Before you start

You need:

- a directory with one checkout per repository
- the names of the descriptor files, including those that define your groups and users
- Node.js, Yarn, Python 3 and a C++ toolchain ([requirements](./index.md))
- a PostgreSQL server whose user may create databases

## 1. Create the app

```sh
echo portal | npx --yes @backstage/create-app@0.9.5 --path portal
cd portal
```

This installs the dependencies too. All later commands run in the `portal` directory.

## 2. Describe the catalog

Save this file as `app-config.production.yaml`, in place of the one that exists. Replace `/srv/catalog`, `org.yaml` and the PostgreSQL address with your own.

```yaml
app:
  title: Acme developer portal
  baseUrl: http://127.0.0.1:8080

backend:
  baseUrl: http://127.0.0.1:8080
  listen:
    host: 127.0.0.1
    port: 8080
  cors:
    origin: http://127.0.0.1:8080
  database:
    client: pg
    connection:
      host: 127.0.0.1
      port: 5432
      user: postgres
      password: ${POSTGRES_PASSWORD}
  auth:
    externalAccess:
      - type: static
        options:
          token: ${CATALOG_TOKEN}
          subject: catalog-reader
        accessRestrictions:
          - plugin: catalog

catalog:
  processingInterval: { seconds: 10 }
  orphanStrategy: delete
  rules:
    - allow: [API, Component, Domain, Group, Location, Resource, System, User]
  locations:
    - type: file
      target: /srv/catalog/*/catalog-info.yaml
    - type: file
      target: /srv/catalog/org/org.yaml
```

| Setting | What to put there |
|---|---|
| `backend.database` | The PostgreSQL server. Each plugin creates its own database, such as `backstage_plugin_catalog` |
| `externalAccess` | Who may call the API without signing in. This entry lets the token read and change the catalog, and nothing else |
| `processingInterval` | How often Backstage reads each file again. The default is longer. Use a longer one for a large catalog or for files that are not on disk |
| `rules` | The kinds that files may define. The default rules leave out `Domain`, `Group` and `User` |
| `locations` | The descriptor files. A `*` stands for every repository, new ones included. This list replaces the one with the sample entities of the new app |

## 3. Build and start it

```sh
yarn build:backend
tar xzf packages/backend/dist/bundle.tar.gz --exclude=package.json
```

The build writes archives to `packages/backend/dist`, and the second command unpacks the built files. Keep `--exclude=package.json`. Without it the archive replaces the app's own `package.json` files, and the next `yarn install` or build fails.

Run both commands again after you change the code.

Choose a token of at least 8 characters. Keep it, because every start needs the same one:

```sh
export POSTGRES_PASSWORD=your-database-password
export CATALOG_TOKEN=$(openssl rand -hex 32)
```

Then start the app in the background:

```sh
NODE_ENV=production nohup node packages/backend \
  --config app-config.yaml --config app-config.production.yaml > app.log 2>&1 < /dev/null &
echo $! > app.pid
until curl -sf http://127.0.0.1:8080/.backstage/health/v1/readiness > /dev/null; do sleep 1; done
```

The last line returns once the app is ready. If it does not return, read `app.log`.

`app.log` holds its output. With the address above it warns, once per plugin, that `backend.baseUrl` is a localhost URL. That matters only when other machines must reach the app. Warnings that Kubernetes has no configuration and that there is no events backend do not matter here either.

The app keeps running after you close the terminal. `kill "$(cat app.pid)"` stops it. The second block starts it again with the data it had, as long as the two variables hold the same values. It does not start again by itself after a crash or a reboot. For that, let the system run the `node` command with the same variables, for example as a systemd service with `Restart=always`. To put it behind HTTPS or in a container, see [Deploying Backstage](../deployment/index.md).

## 4. Check that it answers

The first read takes a few seconds after the app answers.

```sh
curl -s -H "Authorization: Bearer $CATALOG_TOKEN" \
  "http://127.0.0.1:8080/api/catalog/entities?filter=kind=component" | jq -r '.[].metadata.name'
```

You see one name per component. Without the header the same request returns HTTP 401. To count every kind:

```sh
curl -s -H "Authorization: Bearer $CATALOG_TOKEN" \
  "http://127.0.0.1:8080/api/catalog/entity-facets?facet=kind" | jq -c '.facets.kind[]'
```

## 5. Check that edits arrive

Change the `lifecycle` of one component and save the file. The app shows the new value within about half a minute. Backstage spreads its reads, so the interval varies a little. The entities of a removed file can take up to a minute to go.

```sh
curl -s -H "Authorization: Bearer $CATALOG_TOKEN" \
  http://127.0.0.1:8080/api/catalog/entities/by-name/component/default/YOUR-COMPONENT | jq .spec.lifecycle
```

An app that reads local checkouts sees what is on disk, so something must update the checkouts.

## When something does not arrive

| What you see | Why, and what to do |
|---|---|
| `package.json` files changed after you unpacked the build | The archive was unpacked without `--exclude=package.json`. Restore the files and run `yarn install` |
| A `NotAllowedError` that names a kind | `catalog.rules` does not list the kind |
| The app stops, and `app.log` says `Failed to instantiate service 'core.httpRouter'` | `CATALOG_TOKEN` is not set, or is shorter than 8 characters |
| HTTP 401 with the token | The app was started with another value of `CATALOG_TOKEN` |
| Nobody can sign in to the web interface | The guest provider works only in development. [Set up a sign-in provider](../auth/index.md) |
| Entities stopped changing | A file has an error, which `app.log` names. Fix the file |
