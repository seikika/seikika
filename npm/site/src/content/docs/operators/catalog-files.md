---
availability:
  requires: [catalog-files]
title: Build a portal from Backstage catalog files
description: Run a shared portal over the catalog-info.yaml files in your repositories, including groups and users, with tokens and Postgres.
sidebar:
  order: 13
---

If your repositories hold `catalog-info.yaml` files, Seikika can read them without a running Backstage. You get the same entities, IDs and relations that the [Backstage connector](/connectors/backstage/) gives, including groups and users. A person's ID is the email in their User file, such as `user:grace@acme.example`, so `owner: user:grace` in a file appears under that ID.

If Backstage still runs, start with [Move from Backstage to Seikika](/operators/migrate-from-backstage/) and come back for its last step.

## Before you start

You need:

- a directory with one checkout per repository, or a GitHub organization and a token that can read its files
- the names of the repositories that define your groups and users
- on your `PATH`, from one release: `seikika`, `seikika-connector-git-files`, `seikika-connector-runner` and `seikika-connector-assessments` ([installation](/start/install/#install-a-connector))
- the [OpenFGA server](https://github.com/openfga/openfga/releases/tag/v1.22.1), which answers permission checks
- a PostgreSQL server where you can create a database

## 1. Create the portal

Name three things that only you can decide: the directory of checkouts, the repositories that may define groups and users, and an administrator.

```sh
seikika init portal --name acme --from-catalog /srv/catalog \
  --org-from org --admin grace@acme.example
```

| Option | What to give it |
|---|---|
| `--from-catalog` | The directory with one checkout per repository |
| `--org-from` | A repository whose files may define groups and users. Repeat it for more |
| `--admin` | The email in a person's User file, or a group such as `group:default/platform` |
| `--name` | A short name for the portal, in lowercase |

Without `--org-from` or `--admin`, the command writes nothing and lists the repositories, people and groups it found. If you name a group as administrator, every member is one. **Name in `--org-from` only repositories whose writers may decide who is in a team.** Membership decides access. Seikika ignores a group or user in any other repository and names the file in its log. Protect the default branch of the repositories you do name.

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

## 2. Check who can read it

`portal/authz/model.fga` holds the permission policy. Every signed-in person can read the catalog. Only an owner, the owning group and administrators see an entity's details. [Read the policy](https://github.com/seikika/seikika/blob/main/examples/backstage-files/authz/model.fga)

The administrator is in `seikika.yaml`, under `authz`:

```yaml
- {user: "user:grace@acme.example", relation: admin, object: portal:acme}
```

To change it, use a person's email or a group with `#member`, such as `group:default/platform#member`. `validate` does not check that they exist.

A kind that has no type in the model is visible to everyone who signs in, so add a type for each kind you add. Group membership comes from the files, and a member of a child group is also a member of its parents. To hide some entities or test the policy, see [Rewrite the permission policy](/operators/migrate-from-backstage/#5-rewrite-the-permission-policy). To carry over a Backstage policy, see [Move a Backstage permission policy](/operators/backstage-permissions/).

## 3. Check what it reads

```sh
seikika install portal
seikika validate portal
seikika connector records --portal portal --name catalog > records.ndjson
wc -l < records.ndjson
```

`validate` prints `0 error(s)`. `records.ndjson` holds one line per entity, so compare the count with what you expect. Problems appear as `connector warn:` lines, such as a file that is not valid YAML or an entity without an owner.

## 4. Start the shared portal

Create a database, then start the portal with it. If you have no PostgreSQL client, skip `createdb` and name a database that already exists. Seikika creates its own tables.

```sh
createdb -h 127.0.0.1 -U postgres seikika
export DATABASE_URL=postgres://postgres:PASSWORD@127.0.0.1:5432/seikika
export SEIKIKA_OPENFGA_BIN=/usr/local/bin/openfga
SEIKIKA_AUTH_MODE=token seikika serve portal --listen 127.0.0.1:8080 --detach
```

Create a token for an administrator. The email is the one in that person's User file. The `read` scope lets the token read the catalog and ask for refreshes, but write nothing.

```sh
seikika token create --user grace@acme.example --scope read --label "Catalog reader"
export SEIKIKA_TOKEN=paste-the-printed-token-here
curl -s -H "Authorization: Bearer $SEIKIKA_TOKEN" \
  "http://127.0.0.1:8080/v1/entities?kind=Component" | jq -r '.items[] | .id, .fields.owner'
```

You see the ID and owner of each component. Every field is under `fields`. Without the header the same request returns HTTP 401. If you see HTTP 403 with the code `identity-unmapped`, no User entity has that email.

A token sees what its person may see. To check that person, request `/v1/me`: an administrator gets `"admin":true`. Everyone else still gets every entity, but some fields come back as `{"redacted":true}`. With this policy those are people's emails and the computed `apiSuppliers`. A script that needs every field needs an administrator's token.

`--detach` returns once the portal answers and has read your files, and prints where its log is. `seikika serve portal --stop` stops it. To run it as a service, see [Deploy and operate a portal](/operators/deploy/). To let people sign in with your identity provider in place of tokens, see [Sign people in from the browser](/operators/browser-sign-in/).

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
| `database "seikika" does not exist` | Create the database as in step 4 |

After a change to `authz`, a portal with a database asks for the digest of the policy it replaces. [Roll out a changed policy](/operators/access/#roll-out-a-shared-policy-on-postgres)

The [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-files) has these files, three small repositories and tests for the policy.
