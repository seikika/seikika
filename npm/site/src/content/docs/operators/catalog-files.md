---
availability:
  requires: [catalog-files]
title: Build a portal from Backstage catalog files
description: Run a shared portal over the catalog-info.yaml files in your repositories, including groups and users, with sign-in, tokens and Postgres.
sidebar:
  order: 13
---

If your teams already maintain `catalog-info.yaml` files, point Seikika at those files. You can build the catalog without running Backstage. The entities, IDs and relationships match those from the [Backstage connector](/connectors/backstage/).

When you check ownership, look up the email address in the User file. A reference such as `owner: user:grace` can resolve to `user:grace@acme.example`.

If Backstage still runs, start with [Move from Backstage to Seikika](/operators/migrate-from-backstage/) and come back for its last step.

## Before you start

You need:

- a directory with one checkout per repository, or a GitHub organization and a token that can read its files
- the `seikika` command on your `PATH` ([installation](/start/install/)). It fetches the other programs in step 2
- a PostgreSQL server. For 0.20, also create an empty database there yourself, for example with `createdb`
- to let people sign in, an application registered with your OpenID Connect provider

**If your repositories have no such files yet,** the Next edition of Seikika can draft them from the `CODEOWNERS` file in each checkout and a list of who is in which team. Write the list as a CSV file, one membership per line, with the email that each person signs in with:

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

Check the owners before you commit. The command takes the first team on the last `CODEOWNERS` rule that covers all files (`*`). It prints the other teams on that rule and lists repositories where it found none. Fill in `type` and `lifecycle` wherever the command left `unknown`, then commit each file to its repository.

**Whoever can write `org.yaml` decides who is in a team,** so give `org` a repository of its own. The files do not follow later changes to `CODEOWNERS`.

For repositories you add later, run the command again. It then needs no `--members`, and names the groups that `org.yaml` lacks.

You can also write the files yourself. They look like this:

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
seikika init portal --name acme --from-catalog /srv/catalog --org-from org
```

| Option | What to give it |
|---|---|
| `--from-catalog` | The directory with one checkout per repository |
| `--org-from` | The repository whose files may define groups and users. Repeat it for more |
| `--name` | A short name for the portal, in lowercase |
| `--owner` | In the Next edition, the group that owns the portal, such as `platform`. It names who is responsible, and the policy gives it no extra access. Without it, the owner is the administrator's group, or else `group:maintainers`, and `init` says if your files lack that group |
| `--admin` | Optional, an administrator. The email in a person's User file, or a group such as `group:default/platform`, which makes every member an administrator |

Without `--org-from`, the command writes nothing and lists the repositories that define groups or users. If no repository defines any, the Next edition creates the portal without them: programs can read it, and people can sign in once you add them.

**Name only repositories whose writers may decide who is in a team.** Membership decides access. Seikika ignores a group or user in any other repository and names the file in its log.

Protect the default branch of the repositories you do name. Give groups and users a repository of their own if you can, because one error among them, or in a file that names their files, keeps all of them as they were.

A portal works without an administrator. Then nobody sees the restricted fields, which are people's `email` and the computed `apiSuppliers`.

The command writes two files: the permission policy, which step 3 covers, and `portal/seikika.yaml`, which holds this connector:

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
| `paths` | `catalog-info.yaml`, and the other descriptor files found at the top of the repositories. `init` leaves out `catalog-info.yaml` files in folders, because many are examples. Add those you want, by path or by a pattern such as `services/**/catalog-info.yaml`. In the Next edition, `init` lists the ones that nothing names, and `--also-path` adds them. Keep a pattern narrow, because a template or test file that it matches can count as a broken file. The portal skips a repository that has none of these files. The Next edition names it in the log |
| `deployment` | The word in front of every name. With `default`, the component `payments` is `component:default/payments` |
| `orgFrom` | The repositories that may define groups and users. In the Next edition, an empty list says that none may |

A `Location` entity adds more files from its own repository, by path or pattern. Seikika does not follow a URL or a path that leaves the repository.

GitHub lists only part of the files of a repository with many thousands of files, and there Seikika follows paths and logs each pattern it skips. In the Next edition, it lists the folder of a pattern by itself there, and skips the pattern only if that folder is too large as well.

**To read GitHub instead of checkouts,** remove `root` and set `org` to your GitHub organization and `token: ${env:GITHUB_TOKEN}`. Then add `freshness` beside `records`, with a value such as `backstage-component: 5m` for every kind. It says how old each kind may get before the portal reads it again.

## 2. Install and check what it reads

```sh
seikika install portal
seikika connector records --portal portal --name catalog > records.ndjson
wc -l < records.ndjson
```

`install` fetches what this machine lacks: the [Backstage package](https://github.com/seikika/seikika/tree/main/packages/backstage), three connectors from the release of your `seikika`, and the [OpenFGA server](https://github.com/openfga/openfga/releases/tag/v1.23.1), which answers permission checks. It checks the connectors against the checksums of the release, and OpenFGA against a digest in `seikika`. It records digests of the package and the connectors in `portal/seikika.lock`, and later installs must match them, so keep that file with the portal. It uses connectors and an `openfga` that are already on your `PATH`.

`records.ndjson` holds one line per entity, so compare the count with what you expect. Problems appear as `connector warn:` lines, such as a file that is not valid YAML or an entity without an owner. In a repository that `orgFrom` names, an error in a file with groups or users stops the command and it prints that error.

## 3. Review who can read it

`portal/authz/model.fga` holds the permission policy. Every signed-in person can read the catalog. Only an owner, the owning group and administrators see an entity's details. [Read the policy](https://github.com/seikika/seikika/blob/main/examples/backstage-files/authz/model.fga)

An administrator is a line in `seikika.yaml`, under `authz`:

```yaml
- {user: "user:grace@acme.example", relation: admin, object: portal:acme}
```

To add one, use a person's email or a group with `#member`, such as `group:default/platform#member`. `validate` does not check that they exist.

In the Next edition, the policy that `init` writes also lets the members of a group see the owner-only fields of that group.

A kind that has no type in the model is visible to everyone who signs in, so add a type for each kind you add. Group membership comes from the files, and a member of a child group is also a member of its parents. To hide some entities or test the policy, see [Rewrite the permission policy](/operators/migrate-from-backstage/#5-rewrite-the-permission-policy). To carry over a Backstage policy, see [Move a Backstage permission policy](/operators/backstage-permissions/).

In the Next edition a changed policy goes live when you [restart the portal with it](#change-the-portal-later). In 0.20 and earlier it needs an approval first. Change it now if this one does not fit.

## 4. Start the shared portal

Put the settings in a file that only you can read. Seikika creates its own tables. In the Next edition, `serve` also creates the database when it does not exist and its user may.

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

Tokens work in both modes. Create one for a program that reads the catalog. The name is yours to choose, and must not be a person's. The `read` scope lets the token read the catalog through the HTTP API, but write nothing. The command prints only the token to standard output.

```sh
seikika token create --user catalog-reader --scope read > token
curl -fsS -H "Authorization: Bearer $(cat token)" \
  "http://127.0.0.1:8080/v1/entities?kind=Component" |
  jq '{snapshot, next_cursor, components: [.items[] | {id, owner: .fields.owner}]}'
```

The first page shows up to 100 component IDs and owners. If `next_cursor` has a value, set `cursor` to that value and repeat the request with `--get --data-urlencode "cursor=$cursor"` after `curl`. Save each page until `next_cursor` is `null`, even if a page is short. If `snapshot` changes between pages, start over to get one consistent list.

Every field is under `fields`. IDs are in lowercase, whatever the file says. The people in a team are in the `members` field of its Group, by email. Without the header the same request returns HTTP 401. In the browser, the components are at `http://127.0.0.1:8080/#catalog/Component`.

This token reads every entity, with its owner, lifecycle and relations. The restricted fields come back as `{"redacted":true}`. A person's ID holds the email too, so few programs need more.

For one that does, or for a person, create the token with the email in a User file, such as `--user grace@acme.example`. It sees what that person may see.

If you see HTTP 403 with the code `identity-unmapped`, no User entity has that email. `/v1/me` shows who a token stands for, with `"admin":true` for an administrator.

`--detach` returns once the portal answers and has read your files, or says after 15 seconds that it still reads. It prints where its log is. `seikika serve portal --stop` stops it.

In the Next edition, a server that crashes starts again by itself with the data it had. After a reboot, and in 0.20 after a crash, run the same `serve` command, or let the system run `seikika serve portal --listen 127.0.0.1:8080` without `--detach`, with the same variables, for example as a systemd service with `Restart=always`. Run `install` as the user that the service runs as, because the programs are in that user's cache.

To put the portal behind HTTPS or in a container, see [Deploy and operate a portal](/operators/deploy/).

### Look at the pages without a provider

In token mode a browser shows only **Sign in to continue**. To look at the pages on your own machine first, run a second copy that keeps nothing in the database:

```sh
env -u DATABASE_URL SEIKIKA_AUTH_MODE=dev seikika serve portal --listen 127.0.0.1:8081
```

Open `http://127.0.0.1:8081/?as=grace@acme.example` with the email of a person in your catalog. Anyone who can reach that address can act as anyone, so keep it on `127.0.0.1`.

## 5. Check that edits arrive

Change the `lifecycle` of one component and save the file. A portal that reads local checkouts notices within a few seconds, also when you add a repository. Then it shows the new value. Write the slash in an entity's ID as `%2F`:

```sh
curl -s -H "Authorization: Bearer $(cat token)" \
  "http://127.0.0.1:8080/v1/entities/component:default%2FYOUR-COMPONENT" | jq .fields.lifecycle
```

The API writes the slash in an ID as `%2F`. The command `seikika get` needs a token without `--scope`, such as one for a person. It shows the owner too. In the Next edition, `seikika owner` prints the owner alone. Set `SEIKIKA_URL` if the portal is not at `http://127.0.0.1:8080`.

In this setup, nobody can [refresh](/users/refresh/) one entity, because an entity's relations come from all the files together. The request fails with `not-refreshable`.

The portal sees what is on disk, so something must update the checkouts. Run a script such as this one every minute, for example from cron, and raise an alert when it fails or stops running, because the portal cannot tell old files from current ones:

```sh
status=0
for repo in /srv/catalog/*/; do
  git -C "$repo" fetch --quiet origin &&
    git -C "$repo" reset --quiet --hard '@{upstream}' || status=1
done
exit $status
```

Update the checkouts in place instead of deleting them to clone them again. A portal that reads GitHub, or [another code host](https://seikika.com/next/operators/code-hosts/) in the Next edition, shows the change within the `freshness` interval, plus the time of one read.

**When the portal remembers what a broken file declared, it keeps those records.** Other known entries continue to update. In the Next edition, a `Location` that names a file which does not exist, such as a misspelled one, also keeps what its repository declared before. The log names each file. An administrator can also ask the portal, which names the first one. Set `ADMIN_TOKEN` to the token of one, which can have `--scope read`:

```sh
curl -s -H "Authorization: Bearer $ADMIN_TOKEN" http://127.0.0.1:8080/v1/connectors |
  jq -r '.connectors[].failed_reads // {} | .[].error.message' | sort -u
```

The command prints nothing when all is well. For an alert, use `seikika_connector_incomplete_read` in [the metrics](/operators/observability/). It is 1 while a file is left out or a name leads nowhere.

A portal that has never read the file without the error counts the read in `seikika_connector_failed_reads` instead, so alert on both. In the Next edition, it is also 1 while an entity is declared twice or a `kind` is misspelled, and `seikika_connector_held_removals` counts the removals that the portal holds back. In 0.20 these show only in the log: look for `is declared`, `kinds not read` and `held resync deletes`.

**Before an upgrade or a connector settings change, repair broken files and resolve duplicate declarations.** Save the component IDs and owners from step 4. An ordinary restart with Postgres preserves the connector’s history. In 0.20, an upgrade or a settings change can clear it. The Next edition still knows which repository holds each entity afterward. Without Postgres, every restart clears all of it.

**Repair the files that step 2 warns about before you start a new portal.** In 0.20, a new portal may show almost no entries while a single file is broken. In the Next edition it shows every entry it can read. Until you repair the files there, another repository can declare an entity that a broken file holds, and the portal shows that one.

Once both can be read, it chooses neither. The same holds later for a new name that somebody declares while your file is broken. What each repository held before stays with it.

**After the history is cleared,** the portal no longer knows who held what. While a file is unreadable, or a `Location` names one that does not exist, it then defers new entries that another repository might also declare. This can delay a healthy file too.

Trusted groups and users can still update independently. If two repositories claim the same entity after repair, it chooses neither.

A saved record can remain visible until the next complete read. A shared portal without Postgres may show almost nothing until the file is repaired.

Keep the declaration in the intended repository, wait for a complete read, then compare owners with your saved list. If you use owner-only fields, check one with two non-admin accounts before reopening access. A member of the owning group should see its value. A nonmember should see a redaction. The file export in step 2 shows readable declarations and cannot verify portal access.

**To find the file of an entity,** in the Next edition, read its annotation `backstage.io/managed-by-location` in `/v1/entities`. It holds the repository and path, or the address on GitHub. The [Backstage-compatible API](/operators/migrate-from-backstage/) names the portal there instead.

## 6. Check files before they are merged

In the Next edition, add one step to the CI of each repository that has catalog files. It fails when merging the change would remove an entity, keep one from changing or give one to somebody by mistake. It names the file and the reason, in the words of the portal's log and alerts. Use the version of your portal for `VERSION`, 0.21.0 or later.

On GitHub, `.github/workflows/catalog.yml`:

```yaml
name: catalog
on: {pull_request: {}}
permissions: {contents: read}
jobs:
  catalog:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: seikika/seikika/actions/catalog-check@vVERSION
        with:
          seikika-version: VERSION
          portal-url: ${{ vars.SEIKIKA_URL }}
          portal-token: ${{ secrets.SEIKIKA_TOKEN }}
```

On GitLab, in `.gitlab-ci.yml`:

```yaml
catalog:
  image: {name: "ghcr.io/seikika/seikika:VERSION", entrypoint: [""]}
  variables: {GIT_DEPTH: 0}
  rules: [{if: $CI_PIPELINE_SOURCE == "merge_request_event"}]
  script: [seikika catalog check]
```

Give all repositories the variables `SEIKIKA_URL`, the address of your portal, and `SEIKIKA_TOKEN`, a token with `--scope read` that CI keeps secret. On GitHub these are an organization variable and secret, on GitLab group variables that branches which are not protected can read. With them, the check asks the portal whether another repository has the entity already, and whether the group that owns it exists. Without them it leaves both out.

The runner must reach the portal. A change from a fork usually gets no secrets, and then the check fails.

Then make the job required: a required status check on GitHub, or **Pipelines must succeed** on GitLab. In another CI system or on your own machine, name the branch that the change goes into, with the whole history in the checkout: `seikika catalog check --base origin/main`.

```text
error: shop/svc/pay.yaml: not valid YAML: duplicate entry with key "apiVersion". A `---` may be missing between two entities
error: shop/svc/web.yaml: component:default/web is no longer declared, so the portal removes it. If that is meant, write `Catalog-Removes: component:default/web` in a commit message of this change
```

| The job fails for | What the portal would do |
|---|---|
| A file that is not valid YAML, an entry without a required field, a misspelled or missing `kind`, a `Location` that names no file | Keep what was declared before, and stop updating it. It never shows a new entry |
| An entity that no file declares any more, also after a rename or a move out of `paths` | Remove it, with the access that its owner had |
| An entity that two files declare | Use one of them, so its owner may not be the one in the file you read |
| Groups and users in a repository that `orgFrom` does not name | Ignore them |
| An owner that does not exist, where the check can know it | Show the entity with an owner that nobody belongs to |

Two kinds of repositories need an option, or the input of the same name in the action:

| Your repository | Option |
|---|---|
| Has catalog files other than `catalog-info.yaml` | `--path org.yaml`, with every entry of `paths` in the portal. The action's input is `paths`, one per line |
| Defines the groups and users | `--org`, or `org: true`. The check then reads them too. Without a portal to ask, it fails for an owner that the repository does not declare, if it declared every owner before the change |

**To remove an entity on purpose,** write the line that the error shows in a commit message of the change. A comma separates several entities. To move one to another repository, remove it first, wait until the portal has read that, and then add it. A new owner that exists does not fail the job. The check prints it as a note, for the reviewer.

What was wrong before the change is a note too, so you can add the check to a catalog that still has mistakes. Read the notes when somebody leaves: while a file with groups or users is broken, the portal keeps everyone's membership, so the person you remove keeps access until the file is repaired.

Without a base to compare with, the check says so, and every mistake fails it. Exit code 1 means a mistake, and 2 that the check could not tell, such as when the portal does not answer.

The check does not see two open changes that add the same entity. The portal does when both are merged: the first one that it read keeps the entity, and the [alert](#5-check-that-edits-arrive) fires. The check also does not read the portal's own configuration. For that, run `seikika connector records --portal portal --name catalog --strict` in the CI of the repository that holds `portal`.

## When something does not arrive

| What you see | Why, and what to do |
|---|---|
| The log says `groups and users in … are not read` | The repository is not in `orgFrom`. Add it if its writers may decide who is in a team |
| `groups and users decide access, so they are read only from repositories you name` | `records` lists `backstage-group` or `backstage-user`, but the connector has no `orgFrom` |
| The log says `no such file` for a file that a `Location` names | The name has a mistake, or somebody removed the file. Correct or remove the target. Until then, in the Next edition, the read counts as incomplete, and the entities of the file stay, as in Backstage. In 0.20 only groups and users stay |
| `… is declared more than once in …; the last one is used` | One file declares the entity twice. The Next edition uses the last one, as Backstage does. 0.20 uses the first. Between two files of one repository Seikika uses the first path, which can differ from Backstage |
| `backstage.orgFrom` names a repository `which is not among the repositories read` | Someone removed or renamed the repository, so all groups and users stay as they were. Take it off `orgFrom` before you remove it |
| An API's definition is missing, or `unknown` in the compatible API | Its `$text` names a URL, a missing file or one over 3 MiB. Save the text as a smaller file in the same repository. For one over the limit, remove spaces, examples or `x-` keys that its readers do not need |
| The log says `a Location needs a`, or that a kind `names files as a Location does` | A word in the `Location` is misspelled, such as `tagets`. Correct it. The Next edition logs this and keeps the entities it named |
| The log says `duplicate entry with key` | A key is written twice. The cause is often a missing `---` between two entities. Backstage refuses such a file too |
| An entity stops changing, and the log says `what it declared before stays until it is repaired` | Its file has an error, which the same line names. Correct the file |
| `the directory … is gone from` | In the Next edition, the entities of a checkout that disappears stay, because it may only be cloned again or not mounted. Put it back. If you removed it on purpose, make an empty directory with its name, and delete that after the next read. In 0.20, its entities go away within seconds |
| An entity disappeared after an edit | In 0.20, a misspelled `kind`, such as `Componet`, removes the entity. Later releases keep it and log the file |
| The log says `groups and users stay as they were until this is fixed` | The file it names has an error, or two files declare the same group or user. Seikika keeps the last good membership until you fix it, so **someone you removed keeps access until then**. To cut it off at once, run `seikika token revoke --user EMAIL`, and disable a person who signs in with a browser at your identity provider. Other known entries can still update |
| `… is declared in …, so it is left out` | Two repositories declare the same entity. Its owner may have access, so Seikika does not guess. Remove one of them. A connector that remembers the original repository keeps its declaration |
| The log says `new catalog entries are waiting` | Repair the unreadable file or missing Location target named in the log, then check for duplicate declarations |
| A component is missing | Its file already had an error when the portal first read it, such as invalid YAML or no `spec.owner`. The log names the file, and **Operations** lists the five newest warnings of each connector |
| Components you deleted are still there | A read that would remove 90% or more of a kind is held, unless the kind had only one entity. A small trial catalog meets this easily. In the Next edition, an administrator can [accept the removal](/operators/observability/#fix-a-connector-that-fails-or-falls-behind). In 0.20, put the files back, then delete them a few at a time and wait for a read in between. [Why the portal keeps them](/operators/observability/#fix-a-connector-that-fails-or-falls-behind) |
| `kind "Componet" is not read, but Component is` | The kind is misspelled. Correct it |
| `kinds not read` | The connector reads the seven kinds in `records`. It skips others, such as `Template` |
| An API without a definition | `$text` must name a file in the same repository. Seikika does not fetch URLs |
| `"redacted":true` in place of a value | Check `/v1/me` and the field’s access rule. An owner may read an owner-only field. Administrator-only fields require the `admin` relation in `authz` |
| `database "seikika" does not exist` | Create the database. The Next edition does so itself if the user in `DATABASE_URL` may |
| `authorization needs the openfga binary` | Run `seikika install portal` as the user that runs `serve`, or set `SEIKIKA_OPENFGA_BIN` to your own copy |

## Change the portal later

In the Next edition, a change to `seikika.yaml` or the policy goes live when you restart the portal:

```sh
seikika serve portal --stop
seikika serve portal --listen 127.0.0.1:8080 --detach
```

Going back to a version that the database already served needs your approval. This stops an older copy of the portal from putting back old permissions. In 0.20 and earlier, each change needs it. The command then fails with `policy-not-approved` and prints the setting to use. The portal still runs, so stop it, then start it with that setting:

```sh
seikika serve portal --stop
SEIKIKA_REPLACES_POLICY=VALUE_FROM_THE_MESSAGE \
  seikika serve portal --listen 127.0.0.1:8080 --detach
```

With several instances, [roll out the change](/operators/access/#roll-out-a-shared-policy-on-postgres) beside the running ones.
