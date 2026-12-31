---
availability:
  requires: [catalog-files]
title: Keep a catalog from files healthy
description: Find broken catalog files, check changes before they are merged, and change a portal that reads catalog-info.yaml files.
sidebar:
  order: 14
---

Use this page once your portal reads `catalog-info.yaml` files. [Build a portal from Backstage catalog files](/operators/catalog-files/) sets it up.

## What the connector reads

`init` writes these settings to `portal/seikika.yaml`, under the connector's `config`:

| Setting | What it does |
|---|---|
| `paths` | `catalog-info.yaml`, and the other descriptor files found at the top of the repositories. `init` leaves out `catalog-info.yaml` files in folders, because many are examples. Add those you want, by path or by a pattern such as `services/**/catalog-info.yaml`. In the Next edition, `init` lists the ones that nothing names, and `--also-path` adds them. Keep a pattern narrow, because a template or test file that it matches can count as a broken file. The portal skips a repository that has none of these files. The Next edition names it in the log |
| `deployment` | The word in front of every name. With `default`, the component `payments` is `component:default/payments` |
| `orgFrom` | The repositories that may define groups and users. In the Next edition, an empty list says that none may |

A `Location` entity adds more files from its own repository, by path or pattern. Seikika does not follow a URL or a path that leaves the repository. GitHub lists only part of the files of a repository with many thousands of files, and there Seikika follows paths and logs each pattern it skips. In the Next edition, it lists the folder of a pattern by itself there, and skips the pattern only if that folder is too large as well.

## When a file is broken

**When the portal remembers what a broken file declared, it keeps those records.** Other known entries continue to update. In the Next edition, a `Location` that names a file which does not exist, such as a misspelled one, also keeps what its repository declared before. The log names each file. An administrator can also ask the portal, which names the first one. Set `ADMIN_TOKEN` to the token of one, which can have `--scope read`:

```sh
curl -s -H "Authorization: Bearer $ADMIN_TOKEN" http://127.0.0.1:8080/v1/connectors |
  jq -r '.connectors[].failed_reads // {} | .[].error.message' | sort -u
```

The command prints nothing when all is well. For an alert, use `seikika_connector_incomplete_read` in [the metrics](/operators/observability/). It is 1 while a file is left out or a name leads nowhere. A portal that has never read the file without the error counts the read in `seikika_connector_failed_reads` instead, so alert on both. In the Next edition, it is also 1 while an entity is declared twice or a `kind` is misspelled, and `seikika_connector_held_removals` counts the removals that the portal holds back. In 0.20 these show only in the log: look for `is declared`, `kinds not read` and `held resync deletes`.

**Before an upgrade or a connector settings change, repair broken files and resolve duplicate declarations.** Save the component IDs and owners, as in the [setup guide](/operators/catalog-files/#4-check-the-running-portal). An ordinary restart with Postgres preserves the connector’s history. In 0.20, an upgrade or a settings change can clear it. The Next edition still knows which repository holds each entity afterward. Without Postgres, every restart clears all of it.

**Repair the files that `seikika connector records` warns about before you start a new portal.** In 0.20, a new portal may show almost no entries while a single file is broken. In the Next edition it shows every entry it can read. Until you repair the files there, another repository can declare an entity that a broken file holds, and the portal shows that one. Once both can be read, it chooses neither. The same holds later for a new name that somebody declares while your file is broken. What each repository held before stays with it.

**After the history is cleared,** the portal no longer knows who held what. While a file is unreadable, or a `Location` names one that does not exist, it then defers new entries that another repository might also declare. This can delay a healthy file too. Trusted groups and users can still update independently. If two repositories claim the same entity after repair, it chooses neither. A saved record can remain visible until the next complete read. A shared portal without Postgres may show almost nothing until the file is repaired.

Keep the declaration in the intended repository, wait for a complete read, then compare owners with your saved list. If you use owner-only fields, check one with two non-admin accounts before reopening access. A member of the owning group should see its value. A nonmember should see a redaction. The output of `seikika connector records` shows readable declarations and cannot verify portal access.

**To find the file of an entity,** in the Next edition, read its annotation `backstage.io/managed-by-location` in `/v1/entities`. It holds the repository and path, or the address on GitHub. The [Backstage-compatible API](/operators/migrate-from-backstage/) names the portal there instead.

## Check files before they are merged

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

Give all repositories the variables `SEIKIKA_URL`, the address of your portal, and `SEIKIKA_TOKEN`, a token with `--scope read` that CI keeps secret. On GitHub these are an organization variable and secret, on GitLab group variables that branches which are not protected can read. With them, the check asks the portal whether another repository has the entity already, and whether the group that owns it exists. Without them it leaves both out. The runner must reach the portal. A change from a fork usually gets no secrets, and then the check fails.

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

What was wrong before the change is a note too, so you can add the check to a catalog that still has mistakes. Read the notes when somebody leaves: while a file with groups or users is broken, the portal keeps everyone's membership, so the person you remove keeps access until the file is repaired. Without a base to compare with, the check says so, and every mistake fails it. Exit code 1 means a mistake, and 2 that the check could not tell, such as when the portal does not answer.

The check does not see two open changes that add the same entity. The portal does when both are merged: the first one that it read keeps the entity, and the [alert](#when-a-file-is-broken) fires. The check also does not read the portal's own configuration. For that, run `seikika connector records --portal portal --name catalog --strict` in the CI of the repository that holds `portal`.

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
| HTTP 403 with the code `identity-unmapped` | No User entity has the email of the token or person. `/v1/me` shows who a token stands for |
| `not-refreshable` | Nobody can [refresh](/users/refresh/) one entity here, because its relations come from all the files together. The portal reads a changed file by itself |
| `database "seikika" does not exist` | Create the database. The Next edition does so itself if the user in `DATABASE_URL` may |
| `authorization needs the openfga binary` | Run `seikika install portal` as the user that runs `serve`, or set `SEIKIKA_OPENFGA_BIN` to your own copy |

## Change the portal later

To add an administrator, add a line to `seikika.yaml`, under `authz` and `static`. Use the email in a person's User file, or a group with `#member`, such as `group:default/platform#member`. `validate` does not check that they exist.

```yaml
- {user: "user:grace@acme.example", relation: admin, object: portal:acme}
```

A kind that has no type in `authz/model.fga` is visible to everyone who signs in, so add a type for each kind you add.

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
