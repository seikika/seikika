---
id: catalog-files
title: Set up a portal over existing catalog files
description: Run a Backstage app over the catalog-info.yaml files in your repositories, including groups and users, with sign-in, an API token and PostgreSQL.
---

If your repositories hold `catalog-info.yaml` files, a new Backstage app can serve them, including groups and users. This page takes you from an empty directory to an app that runs in the background, keeps its catalog in PostgreSQL, lets people sign in with your OpenID Connect provider, answers API requests that carry a token, and picks up edits by itself.

## Before you start

You need:

- a directory with one checkout per repository
- the names of the descriptor files, including those that define your groups and users
- Node.js, Yarn, Python 3 and a C++ toolchain ([requirements](./index.md))
- a PostgreSQL server whose user may create databases

- an application registered with your OpenID Connect provider

**If your repositories have no such files yet,** write one `catalog-info.yaml` per repository, and one file with your groups and users:

```yaml
# payments/catalog-info.yaml
apiVersion: backstage.io/v1alpha1
kind: Component
metadata: { name: payments }
spec: { type: service, lifecycle: production, owner: platform }
```

```yaml
# org/org.yaml
apiVersion: backstage.io/v1alpha1
kind: Group
metadata: { name: platform }
spec: { type: team, children: [] }
---
apiVersion: backstage.io/v1alpha1
kind: User
metadata: { name: grace }
spec: { profile: { displayName: Grace, email: grace@acme.example }, memberOf: [platform] }
```

## 1. Create the app

```sh
echo portal | npx --yes @backstage/create-app@0.9.5 --path portal
cd portal
```

This installs the dependencies too. All later commands run in the `portal` directory.

Add sign-in with your provider, and remove the guest sign-in that a new app has:

```sh
yarn --cwd packages/backend add @backstage/plugin-auth-backend-module-oidc-provider@0.4.24
yarn --cwd packages/app add @backstage/core-app-api@1.20.9
sed -i 's/plugin-auth-backend-module-guest-provider/plugin-auth-backend-module-oidc-provider/' packages/backend/src/index.ts
sed -i '/^auth:/,/^[^ #]/{/^auth:/d;/^ /d}' app-config.yaml
```

Peer dependency warnings from `yarn add` do not matter here. Save this file as `packages/app/src/modules/auth.tsx`:

```tsx
import {
  BackstageIdentityApi,
  OpenIdConnectApi,
  ProfileInfoApi,
  SessionApi,
} from '@backstage/core-plugin-api';
import { OAuth2 } from '@backstage/core-app-api';
import { SignInPage } from '@backstage/core-components';
import { SignInPageBlueprint } from '@backstage/plugin-app-react';
import {
  ApiBlueprint,
  configApiRef,
  createApiRef,
  createFrontendModule,
  discoveryApiRef,
  oauthRequestApiRef,
} from '@backstage/frontend-plugin-api';

const acmeAuthApiRef = createApiRef<
  OpenIdConnectApi & ProfileInfoApi & BackstageIdentityApi & SessionApi
>().with({ id: 'auth.acme' });

const acmeAuthApi = ApiBlueprint.make({
  name: 'acme',
  params: defineParams =>
    defineParams({
      api: acmeAuthApiRef,
      deps: {
        discoveryApi: discoveryApiRef,
        oauthRequestApi: oauthRequestApiRef,
        configApi: configApiRef,
      },
      factory: ({ discoveryApi, oauthRequestApi, configApi }) =>
        OAuth2.create({
          configApi,
          discoveryApi,
          oauthRequestApi,
          environment: configApi.getOptionalString('auth.environment'),
          provider: { id: 'oidc', title: 'Acme', icon: () => null },
          defaultScopes: ['openid', 'profile', 'email'],
        }),
    }),
});

const signInPage = SignInPageBlueprint.make({
  params: {
    loader: async () => props =>
      (
        <SignInPage
          {...props}
          provider={{
            id: 'acme-auth-provider',
            title: 'Acme',
            message: 'Sign in with your Acme account',
            apiRef: acmeAuthApiRef,
          }}
        />
      ),
  },
});

export const authModule = createFrontendModule({
  pluginId: 'app',
  extensions: [acmeAuthApi, signInPage],
});
```

Then use it in `packages/app/src/App.tsx`:

```sh
sed -i "s#^export default#import { authModule } from './modules/auth';\n\n&#; s#features: \[#&authModule, #" packages/app/src/App.tsx
```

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
            permissionAttribute:
              action: read

auth:
  environment: production
  session:
    secret: ${AUTH_SESSION_SECRET}
  providers:
    oidc:
      production:
        metadataUrl: https://id.example.com/.well-known/openid-configuration
        clientId: ${AUTH_OIDC_CLIENT_ID}
        clientSecret: ${AUTH_OIDC_CLIENT_SECRET}
        prompt: auto
        signIn:
          resolvers:
            - resolver: emailMatchingUserEntityProfileEmail

catalog:
  processingInterval: { seconds: 10 }
  orphanStrategy: delete
  rules:
    - allow: [API, Component, Domain, Location, Resource, System]
  locations:
    - type: file
      target: /srv/catalog/*/catalog-info.yaml
    - type: file
      target: /srv/catalog/org/org.yaml
      rules:
        - allow: [Group, User]
```

| Setting | What to put there |
|---|---|
| `backend.database` | The PostgreSQL server. Each plugin creates its own database, such as `backstage_plugin_catalog` |
| `externalAccess` | Who may call the API without signing in. This entry lets the token read the catalog, and nothing else |
| `auth` | Your provider. Give it the redirect address `http://127.0.0.1:8080/api/auth/oidc/handler/frame`. A person gets in when a User has the email that the provider sends. Everyone else is refused |
| `processingInterval` | How often Backstage reads each file again. The default is longer. Use a longer one for a large catalog or for files that are not on disk |
| `rules` | The kinds that files may define. Only `org.yaml` may define groups and users here, because a User is what lets a person sign in |
| `locations` | The descriptor files. A `*` stands for every repository, new ones included. This list replaces the one with the sample entities of the new app |

## 3. Build and start it

```sh
yarn build:backend
tar xzf packages/backend/dist/bundle.tar.gz --exclude=package.json
```

The build writes archives to `packages/backend/dist`, and the second command unpacks the built files. Keep `--exclude=package.json`. Without it the archive replaces the app's own `package.json` files, and the next `yarn install` or build fails.

Run both commands again after you change the code.

Put the secrets in a file that only you can read. Keep it, because every start needs the same values. A token has at least 8 characters:

```sh
umask 077
cat > portal.env <<EOF
export NODE_ENV=production
export POSTGRES_PASSWORD=your-database-password
export CATALOG_TOKEN=$(openssl rand -hex 32)
export AUTH_SESSION_SECRET=$(openssl rand -hex 32)
export AUTH_OIDC_CLIENT_ID=your-client-id
export AUTH_OIDC_CLIENT_SECRET=your-client-secret
EOF
cat > run.sh <<'EOF'
#!/bin/bash
# Runs the app and starts it again if it crashes.
cd "$(dirname "$0")" && . ./portal.env
echo $$ > app.pid
trap 'kill $app; exit' TERM
while true; do
  node packages/backend --config app-config.yaml --config app-config.production.yaml &
  app=$!
  wait $app
  sleep 3
done
EOF
chmod 700 run.sh
```

Then start the app in the background:

```sh
. ./portal.env
setsid nohup ./run.sh > app.log 2>&1 < /dev/null &
curl -sf --retry 60 --retry-delay 1 --retry-all-errors -o /dev/null \
  http://127.0.0.1:8080/.backstage/health/v1/readiness || tail -n 40 app.log
```

The last command returns once the app is ready. After a minute without an answer it prints the end of `app.log`. In the browser, `http://127.0.0.1:8080` now shows the sign-in page. The catalog opens on the components that you own, so select **All** to see the rest, or open `http://127.0.0.1:8080/?filters[kind]=component&filters[user]=all`.

`app.log` holds its output. With the address above it warns, once per plugin, that `backend.baseUrl` is a localhost URL. That matters only when other machines must reach the app. Warnings that Kubernetes has no configuration and that there is no events backend do not matter here either.

The app keeps running after you close the terminal. `kill "$(cat app.pid)"` stops it. The second block starts it again with the data it had. It starts again by itself after a crash, but not after a reboot. For that, let the system run the `node` command with the same variables, for example as a systemd service with `Restart=always`. To put it behind HTTPS or in a container, see [Deploying Backstage](../deployment/index.md).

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
| `unable to resolve user identity` at sign-in | No User in the catalog has the email that the provider sent |
| Entities stopped changing | A file has an error, which `app.log` names. One such file stops the updates of every file that the same `target` names. Fix the file |
