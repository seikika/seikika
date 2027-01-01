---
availability:
  requires: [catalog-files]
title: Build a shared portal from catalog files
description: Run a shared portal over the catalog-info.yaml files in your repositories, including groups and users, with sign-in, tokens and Postgres.
sidebar:
  order: 13
---

This guide sets up a portal for your team, with sign-in and a database. To see your services on your own machine first, start with [three commands and no database](/start/your-services/).

If your repositories hold `catalog-info.yaml` files, Seikika reads them without a running Backstage. You get the same entities and relations that the [Backstage connector](/connectors/backstage/) gives. If Backstage still runs, start with [Move from Backstage to Seikika](/operators/migrate-from-backstage/).

You need:

- a directory with one checkout per repository. The portal can also [read GitHub](#read-github-instead-of-checkouts)
- the `seikika` command on your `PATH` ([installation](/start/install/)). It fetches the other programs in step 2
- a PostgreSQL server. `serve` creates its database if the user in `DATABASE_URL` may
- to let people sign in, an application registered with your OpenID Connect provider

**The check in step 4 and the lines in step 6 need release 0.24, which is the Next edition until it is published.** With release 0.23, replace `--sources` with `--url http://127.0.0.1:8080` in step 4 and use the token of an administrator. In step 6, turn on [documentation](/operators/documentation/) and [tools](/operators/tool-panels/) yourself.

## 1. Create the portal

**If your repositories have no such files yet,** draft them first. [Draft the files](#draft-the-files) shows how.

Name the directory of checkouts, the repository that defines your groups and users, and the group that owns the portal.

```sh
umask 022
seikika init portal --name acme --from-catalog /srv/catalog --org-from org --owner platform
```

Membership decides access, so **name in `--org-from` only repositories whose writers may decide who is in a team.** Groups and users in other repositories are ignored. `--owner` says who is responsible and gives no access. Add `--admin grace@acme.example` for an administrator. Without one, nobody sees the restricted fields, which are people's `email` and the computed `apiSuppliers`.

The command writes `portal/seikika.yaml` and the permission policy `portal/authz/model.fga`. With that policy, everyone who signs in can read the catalog, and only an owner, the owning group and administrators see an entity's details. To hide more, [rewrite the policy](/operators/migrate-from-backstage/#5-rewrite-the-permission-policy).

## 2. Install and check what it reads

```sh
seikika install portal
seikika connector records --portal portal --name catalog > records.ndjson
wc -l < records.ndjson
```

`install` fetches the connectors and the [OpenFGA](https://openfga.dev/) server, which answers permission checks, and compares each with a known digest. Keep `portal/seikika.lock`, where it records them. `records.ndjson` holds one line per entity. A `connector warn:` line names a file with a problem. Repair those files first.

## 3. Start the shared portal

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
seikika token create --user catalog-reader --scope read > token
```

Give the provider the redirect address `SEIKIKA_PUBLIC_URL` followed by `/auth/callback`. The public URL and the issuer must use HTTPS, except on a loopback address. A person gets in when exactly one User file has the email that the provider sends. Everyone else is refused, and there is no guest access. **Without a provider,** set `SEIKIKA_AUTH_MODE=token` and leave out the four settings after it. [All sign-in settings](/operators/browser-sign-in/).

The token is for a program: any name that is no person's may read every entity and change nothing. It does not see the restricted fields. A token for those needs the name of an administrator, such as `--user grace@acme.example`. `--detach` returns once the portal has read your files. It starts the server again after a crash, but not after a reboot. `seikika serve portal --stop` stops it. To start it with the machine, use [the systemd service of the Linux example](https://github.com/seikika/seikika/tree/main/examples/linux-host), as the user who ran `install`.

## 4. Check the running portal

```sh
SEIKIKA_TOKEN=$(cat token) seikika verify portal --sources
```

```text
ok    ready       answers
ok    strangers   refuses the API to no token, a made-up token, and a name in x-seikika-user, …
ok    policy      runs this manifest and access model (9d29cb8bd5c7)
ok    sources     serves the same entities, fields and members as the sources: 70 Component, …
skip  catalog     not checked: needs the token of an administrator
skip  connectors  not checked: needs the token of an administrator
skip  agents      not checked: needs the token of an administrator
```

`--sources` reads your files again and compares every entity, owner, lifecycle and team member with what the portal serves. The last three checks look for failed reads and at the tools for agents. They are skipped for a token that is not an administrator's. When a check fails, the command names each difference and exits with 1. Add `--url` for a portal at another address. Then sign in from a browser, once as a person in the catalog and once as somebody else. The components are at `http://127.0.0.1:8080/#catalog/Component`.

To read the catalog from a program:

```sh
curl -fsS -H "Authorization: Bearer $(cat token)" \
  "http://127.0.0.1:8080/v1/entities?kind=Component&limit=1000" |
  jq -r '.items[] | [.id, .fields.owner, .fields.lifecycle] | @tsv'
```

| In a file | In the portal |
|---|---|
| Component `Payments` | `component:default/payments`, in lowercase |
| `owner: platform` or `owner: group:platform` | `group:default/platform` |
| `owner: user:grace` | `user:grace@acme.example`, by the email in the User file |
| `memberOf: [platform]` on a User | `members` on the Group `group:default/platform`, as emails without `user:` |

If `next_cursor` in the answer is not `null`, repeat the request with `cursor` set to it. A restricted field comes back as `{"redacted":true}`. `/healthz`, `/readyz` and `/metrics` answer without a token, and hold no entities.

## 5. See an edit arrive

The portal watches the directory. A saved edit or a new repository shows within a few seconds. To try that without touching your files, run a second portal in memory on a copy. Replace `payments` with one of your repositories:

```sh
cp -r /srv/catalog /tmp/try && cd /tmp
seikika init try-portal --name try --from-catalog /tmp/try --org-from org > /dev/null
seikika install try-portal
env -i PATH="$PATH" HOME="$HOME" SEIKIKA_AUTH_MODE=dev \
  seikika serve try-portal --listen 127.0.0.1:8081 --detach
mkdir try/new
sed 's/name: .*/name: new/' try/payments/catalog-info.yaml > try/new/catalog-info.yaml
sleep 5
curl -s -H 'x-seikika-user: grace@acme.example' \
  http://127.0.0.1:8081/v1/entities/component:default%2Fnew | jq .fields
seikika serve try-portal --stop && rm -r try try-portal
```

This copy believes whoever names a person, so keep it on `127.0.0.1`. To look at its pages before you have a provider, open `http://127.0.0.1:8081/?as=grace@acme.example`.

The portal sees what is on disk, so update the checkouts every minute, for example from cron, and raise an alert when that fails:

```sh
status=0
for repo in /srv/catalog/*/; do
  git -C "$repo" fetch --quiet origin &&
    git -C "$repo" reset --quiet --hard '@{upstream}' || status=1
done
exit $status
```

## 6. Show documentation and tools

A component's page can show more than its catalog file. Annotations in that file say where to look:

```yaml
metadata:
  name: payments
  annotations:
    backstage.io/techdocs-ref: dir:.
    github.com/project-slug: acme/payments
```

**Documentation is on.** A component with the first annotation shows the Markdown pages in its `docs` folder. To show every repository's README as well, remove the `#` before `readmes: true` in `portal/seikika.yaml`. [More about documentation](/operators/documentation/).

**Builds, incidents and code quality are off,** because each tool needs a secret. `init` finds the tools that your files name and writes a line for each under `include`:

```yaml
# GitHub (12 components) needs secret github-token.
# - {package: github:seikika/seikika/packages/tools/github@vVERSION}
```

Remove the `#` before the package, [add its secret](/operators/tool-panels/#connect-a-tool), then run `seikika install portal` and [restart the portal](/operators/catalog-files-upkeep/#change-the-portal-later). There are packages for GitHub, GitLab, Azure DevOps, Jenkins, Argo CD, SonarQube, PagerDuty, Datadog, Sentry, Jira and Grafana.

Next: [check files before they are merged, find a broken file, and change the portal](/operators/catalog-files-upkeep/), or [put the portal behind HTTPS or in a container](/operators/deploy/).

## Draft the files

`seikika catalog draft` writes the files from the `CODEOWNERS` file in each checkout and a list of who is in which team. Write the list as a CSV file, one membership per line, with the email that each person signs in with:

```text
team,email
platform,grace@acme.example
platform,ada@acme.example
```

```sh
seikika catalog draft /srv/catalog --members teams.csv --dry-run
seikika catalog draft /srv/catalog --members teams.csv
```

Preview the files with the first command. The second writes `catalog-info.yaml` in each checkout and lists groups and users in `org/org.yaml`. It leaves existing files alone.

Check the owners before you commit. The command takes the first team on the last `CODEOWNERS` rule that covers all files (`*`). It prints the other teams on that rule and lists repositories where it found none. Fill in `type` and `lifecycle` wherever the command left `unknown`, then commit each file to its repository. A checkout from GitHub or GitLab, or with a `docs` folder, gets the [annotations that show its builds and pages](#6-show-documentation-and-tools).

**Whoever can write `org.yaml` decides who is in a team,** so give `org` a repository of its own. The files do not follow later changes to `CODEOWNERS`.

For repositories you add later, run the command again. It then needs no `--members`, and names the groups that `org.yaml` lacks.

You can also write the files yourself:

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

## Read GitHub instead of checkouts

In `portal/seikika.yaml`, remove `root` and set `org` to your GitHub organization and `token: ${env:GITHUB_TOKEN}`. Then add `freshness` beside `records`, with a value such as `backstage-component: 5m` for every kind. It says how old each kind may get before the portal reads it again. From release 0.21, the portal also reads [other code hosts](/operators/code-hosts/).
