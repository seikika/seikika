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
  processingInterval: { minutes: 1 }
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
| `processingInterval` | How often Backstage reads each file again. The default is longer |
| `rules` | The kinds that files may define. The default rules leave out `Domain`, `Group` and `User` |
| `locations` | The descriptor files. A `*` stands for every repository, new ones included. This list replaces the one with the sample entities of the new app |

## 3. Build and start it

```sh
yarn build:backend
tar xzf packages/backend/dist/bundle.tar.gz --exclude=package.json
```

The build writes archives to `packages/backend/dist`, and the second command unpacks the built files. Keep `--exclude=package.json`. Without it the archive replaces the app's own `package.json` files, and the next `yarn install` or build fails.

Run both commands again after you change the code.

Choose a token of at least 8 characters, then start the app in the background:

```sh
export POSTGRES_PASSWORD=your-database-password
export CATALOG_TOKEN=$(openssl rand -hex 32)
NODE_ENV=production setsid nohup node packages/backend \
  --config app-config.yaml --config app-config.production.yaml > app.log 2>&1 < /dev/null &
```

`app.log` holds its output. To run it as a service, see [Deploying Backstage](../deployment/index.md).

## 4. Check that it answers

The first read takes up to a minute after the start.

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

Change the `lifecycle` of one component and save the file. The app shows the new value within about two minutes. Backstage spreads its reads, so the interval varies a little.

```sh
curl -s -H "Authorization: Bearer $CATALOG_TOKEN" \
  http://127.0.0.1:8080/api/catalog/entities/by-name/component/default/YOUR-COMPONENT | jq .spec.lifecycle
```

An app that reads local checkouts sees what is on disk, so something must update the checkouts.

## Optional: keep one broken file from stopping the others

With a wildcard location, one file that is not valid YAML stops updates from all the files it matches until someone fixes it. If that matters to you, this module gives each file its own location, and looks for new and removed files every 30 seconds. It is more code to own, and the portal works without it. Save it as `packages/backend/src/catalogDirectory.ts`:

```ts
import {
  coreServices,
  createBackendModule,
} from '@backstage/backend-plugin-api';
import {
  catalogProcessingExtensionPoint,
  locationSpecToLocationEntity,
} from '@backstage/plugin-catalog-node';
import { promises as fs } from 'node:fs';
import path from 'node:path';

export default createBackendModule({
  pluginId: 'catalog',
  moduleId: 'directory',
  register(reg) {
    reg.registerInit({
      deps: {
        catalog: catalogProcessingExtensionPoint,
        config: coreServices.rootConfig,
        scheduler: coreServices.scheduler,
      },
      async init({ catalog, config, scheduler }) {
        const root = config.getString('catalogDirectory.root');
        const names = config.getStringArray('catalogDirectory.files');
        const locationKey = `directory:${root}`;

        catalog.addEntityProvider({
          getProviderName: () => locationKey,
          async connect(connection) {
            await scheduler.scheduleTask({
              id: 'catalog-directory-scan',
              frequency: { seconds: 30 },
              timeout: { seconds: 60 },
              scope: 'local',
              fn: async () => {
                const files: string[] = [];
                for (const directory of await fs.readdir(root)) {
                  for (const name of names) {
                    const file = path.join(root, directory, name);
                    const found = await fs.stat(file).catch(() => undefined);
                    if (found?.isFile()) files.push(file);
                  }
                }
                await connection.applyMutation({
                  type: 'full',
                  entities: files.map(target => ({
                    entity: locationSpecToLocationEntity({
                      location: { type: 'file', target },
                    }),
                    locationKey,
                  })),
                });
              },
            });
          },
        });
      },
    });
  },
});
```

Add the packages it imports, and register it in `packages/backend/src/index.ts` before `backend.start()`:

```sh
yarn workspace backend add @backstage/backend-plugin-api@^1.12.1 @backstage/plugin-catalog-node@^4.0.0
sed -i "s|^backend.start();|backend.add(import('./catalogDirectory'));\n\nbackend.start();|" packages/backend/src/index.ts
```

In `app-config.production.yaml`, set `catalog.locations` to `[]` and add the setting that the module reads. Then build and start the app again as in step 3.

```yaml
catalogDirectory:
  root: /srv/catalog
  files: [catalog-info.yaml, org.yaml]
```

## When something does not arrive

| What you see | Why, and what to do |
|---|---|
| `package.json` files changed after you unpacked the build | The archive was unpacked without `--exclude=package.json`. Restore the files and run `yarn install` |
| A `NotAllowedError` that names a kind | `catalog.rules` does not list the kind |
| HTTP 401 with the token | The app was started without `CATALOG_TOKEN`, or the token is shorter than 8 characters |
| Nobody can sign in to the web interface | The guest provider works only in development. [Set up a sign-in provider](../auth/index.md) |
| Entities stopped changing | A file has an error, which `app.log` names. Fix the file, or see the optional section above |
