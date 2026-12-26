---
availability:
  requires: [catalog-files]
title: Build a portal from Backstage catalog files
description: Run a shared portal over the catalog-info.yaml files in your repositories, including groups and users, with sign-in, tokens and Postgres.
sidebar:
  order: 13
---

If your repositories hold `catalog-info.yaml` files, Seikika can read them without a running Backstage. You get the same entities, IDs and relations that the [Backstage connector](/connectors/backstage/) gives, including groups and users. A person's ID is the email in their User file, such as `user:grace@acme.example`, so `owner: user:grace` in a file appears under that ID.

If Backstage still runs, start with [Move from Backstage to Seikika](/operators/migrate-from-backstage/) and come back for its last step.

## Before you start

You need:

- a directory with one checkout per repository, or a GitHub organization and a token that can read its files
- the `seikika` command on your `PATH` ([installation](/start/install/)). It fetches the other programs in step 2
- a PostgreSQL server
- to let people sign in, an application registered with your OpenID Connect provider

**If your repositories have no such files yet,** write one `catalog-info.yaml` per repository, and one file with your groups and users in a repository of its own:

```yaml
# payments/catalog-info.yaml
apiVersion: backstage.io/v1alpha1
kind: Component
metadata: {name: payments}
spec: {type: service, lifecycle: production, owner: platform}
```

```yaml
# org/org.yaml
apiVersion: backstage.io/v1alpha1
kind: Group
metadata: {name: platform}
spec: {type: team, children: []}
---
apiVersion: backstage.io/v1alpha1
kind: User
metadata: {name: grace}
spec: {profile: {displayName: Grace, email: grace@acme.example}, memberOf: [platform]}
```

## 1. Create the portal

Name the directory of checkouts and the repository that defines your groups and users.

```sh
seikika init portal --name acme --from-catalog /srv/catalog --org-from org --owner platform
```

| Option | What to give it |
|---|---|
| `--from-catalog` | The directory with one checkout per repository |
| `--org-from` | The repository whose files may define groups and users. Repeat it for more |
| `--name` | A short name for the portal, in lowercase |
| `--owner` | The group that owns the portal. Without it, `init` writes `group:maintainers` and says if your files lack that group |
| `--admin` | Optional, an administrator. The email in a person's User file, or a group such as `group:default/platform`, which makes every member an administrator |

Without `--org-from`, the command writes nothing and lists the repositories that define groups or users. **Name only repositories whose writers may decide who is in a team.** Membership decides access. Seikika ignores a group or user in any other repository and names the file in its log. Protect the default branch of the repositories you do name.

A portal works without an administrator. Then nobody sees the restricted fields, which are people's `email` and the computed `apiSuppliers`.

The command writes two files. `portal/seikika.yaml` holds the connector:

```yaml
connectors:
  - name: catalog
    package: builtin:git-files
    runtime: in-image
    config:
      org: acme
      root: /srv/catalog
      paths: [catalog-info.yaml, org.yaml]
      backstage:
        deployment: default
        orgFrom: [org]
    records:
      - backstage-api
      - backstage-component
      - backstage-domain
      - backstage-group
      - backstage-resource
      - backstage-system
      - backstage-user
```

| Setting | What it does |
|---|---|
| `paths` | The descriptor files found at the top of the repositories. Patterns work, such as `services/**/catalog-info.yaml` |
| `deployment` | The word in front of every name. With `default`, the component `payments` is `component:default/payments` |
| `orgFrom` | The repositories that may define groups and users |

A `Location` entity adds more files from its own repository, by path or pattern. Seikika does not follow a URL or a path that leaves the repository.

**To read GitHub instead of checkouts,** remove `root` and set `org` to your GitHub organization and `token: ${env:GITHUB_TOKEN}`. Then add `freshness` beside `records`, with a value such as `backstage-component: 5m` for every kind. It says how old each kind may get before the portal reads it again.

## 2. Install and check what it reads

```sh
seikika install portal
seikika connector records --portal portal --name catalog > records.ndjson
wc -l < records.ndjson
```

`install` fetches what this machine lacks: the [Backstage package](https://github.com/seikika/seikika/tree/main/packages/backstage), three connectors from the release of your `seikika`, and the [OpenFGA server](https://github.com/openfga/openfga/releases/tag/v1.22.1), which answers permission checks. It checks the connectors against the checksums of the release, and OpenFGA against a digest in `seikika`. It records digests of the package and the connectors in `portal/seikika.lock`, and later installs must match them, so keep that file with the portal. It uses connectors and an `openfga` that are already on your `PATH`.

`records.ndjson` holds one line per entity, so compare the count with what you expect. Problems appear as `connector warn:` lines, such as a file that is not valid YAML or an entity without an owner.

## 3. Review who can read it

`portal/authz/model.fga` holds the permission policy. Every signed-in person can read the catalog. Only an owner, the owning group and administrators see an entity's details. [Read the policy](https://github.com/seikika/seikika/blob/main/examples/backstage-files/authz/model.fga)

An administrator is a line in `seikika.yaml`, under `authz`:

```yaml
- {user: "user:grace@acme.example", relation: admin, object: portal:acme}
```

To add one, use a person's email or a group with `#member`, such as `group:default/platform#member`. `validate` does not check that they exist.

A kind that has no type in the model is visible to everyone who signs in, so add a type for each kind you add. Group membership comes from the files, and a member of a child group is also a member of its parents. To hide some entities or test the policy, see [Rewrite the permission policy](/operators/migrate-from-backstage/#5-rewrite-the-permission-policy). To carry over a Backstage policy, see [Move a Backstage permission policy](/operators/backstage-permissions/).

Once a portal has served from its database, a changed policy needs [one more step](/operators/access/#roll-out-a-shared-policy-on-postgres). So change it now if this one does not fit.

## 4. Start the shared portal

Put the settings in a file that only you can read. If the server has no database of that name, `serve` creates it when its user may, and Seikika creates its own tables.

```sh
umask 077
cat > portal.env <<'EOF'
export DATABASE_URL=postgres://postgres:PASSWORD@127.0.0.1:5432/seikika
export SEIKIKA_AUTH_MODE=oidc
export SEIKIKA_ISSUER=https://id.example.com
export SEIKIKA_OIDC_CLIENT_ID=seikika-portal
export SEIKIKA_OIDC_CLIENT_SECRET=CLIENT-SECRET
export SEIKIKA_PUBLIC_URL=http://127.0.0.1:8080
EOF
. ./portal.env
seikika serve portal --listen 127.0.0.1:8080 --detach
```

Give the provider the redirect address `SEIKIKA_PUBLIC_URL` followed by `/auth/callback`. The public URL and the issuer must use HTTPS, except on a loopback address such as this one. A person gets in when exactly one User file has the email that the provider sends. Everyone else is refused, and there is no guest access. For GitHub accounts and other settings, see [Sign people in from the browser](/operators/browser-sign-in/).

**Without a provider,** set `SEIKIKA_AUTH_MODE=token` and leave out the four settings after it. Then people and programs both use tokens.

Tokens work in both modes. Create one for a program that reads the catalog. The name is yours to choose, and must not be a person's. The `read` scope lets the token read the catalog and ask for refreshes, but write nothing. The command prints only the token to standard output.

```sh
seikika token create --user catalog-reader --scope read > token
curl -s -H "Authorization: Bearer $(cat token)" \
  "http://127.0.0.1:8080/v1/entities?kind=Component&limit=200" |
  jq -r '.items[] | .id, .fields.owner'
```

You see the ID and owner of each component. Every field is under `fields`. Without the header the same request returns HTTP 401. In the browser, the components are at `http://127.0.0.1:8080/#catalog/Component`.

This token reads every entity, with its owner, lifecycle and relations. The restricted fields come back as `{"redacted":true}`. A person's ID holds the email too, so few programs need more. For one that does, or for a person, create the token with the email in a User file, such as `--user grace@acme.example`. It sees what that person may see. If you see HTTP 403 with the code `identity-unmapped`, no User entity has that email. `/v1/me` shows who a token stands for, with `"admin":true` for an administrator.

`--detach` returns once the portal answers and has read your files, or says after 15 seconds that it still reads. It prints where its log is. If the server crashes, it starts again by itself with the data it had. `seikika serve portal --stop` stops it. After a reboot, run the same `serve` command, or let the system run `seikika serve portal --listen 127.0.0.1:8080` without `--detach`, with the same variables, for example as a systemd service with `Restart=always`. Run `install` as the user that the service runs as, because the programs are in that user's cache.

To put the portal behind HTTPS or in a container, see [Deploy and operate a portal](/operators/deploy/).

## 5. Check that edits arrive

Change the `lifecycle` of one component and save the file. A portal that reads local checkouts notices within a few seconds, also when you add or remove a repository. Then it shows the new value:

```sh
seikika get component:default/YOUR-COMPONENT
```

To read one entity from the API, write the slash in its ID as `%2F`: `/v1/entities/component:default%2FYOUR-COMPONENT`.

The portal sees what is on disk, so something must update the checkouts. A portal that reads GitHub shows the change within the `freshness` interval, plus the time of one read.

## When something does not arrive

| What you see | Why, and what to do |
|---|---|
| The log says `groups and users in … are not read` | The repository is not in `orgFrom`. Add it if its writers may decide who is in a team |
| `groups and users decide access, so they are read only from repositories you name` | `records` lists `backstage-group` or `backstage-user`, but `orgFrom` is empty |
| Groups and users stop changing, and the log names one of their files | That file has an error, or two files declare the same group or user. Seikika keeps the last good membership until you fix it, so **someone you removed keeps access until then** |
| `… is declared in …, so it is left out` | Two repositories declare the same entity. Its owner may have access, so Seikika does not guess. Remove one of them. A running portal keeps the one it already had |
| `kinds not read` | The connector reads the seven kinds in `records`. It skips others, such as `Template` |
| An API without a definition | `$text` must name a file in the same repository. Seikika does not fetch URLs |
| `"redacted":true` in place of a value | The token's person is not an administrator. Check `/v1/me`, then the `admin` line in `authz` |
| `database "seikika" does not exist` | The user in `DATABASE_URL` may not create databases. Create it as another user |
| `authorization needs the openfga binary` | Run `seikika install portal` as the user that runs `serve`, or set `SEIKIKA_OPENFGA_BIN` to your own copy |

After a change to `authz`, a portal that already served from its database asks for the digest of the policy it replaces. [Roll out a changed policy](/operators/access/#roll-out-a-shared-policy-on-postgres)

The [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-files) has these files, three small repositories and tests for the policy.
