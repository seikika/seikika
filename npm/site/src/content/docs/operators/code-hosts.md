---
availability:
  requires: [code-hosts]
title: Read catalog files from GitLab, Azure DevOps or Bitbucket
description: Point the Git files connector at your code host, with a token that can only read, and know how fast changes arrive.
sidebar:
  order: 14
---

The Git files connector reads `catalog-info.yaml` files, TechDocs pages, decision records and API definitions from GitLab, Azure DevOps and Bitbucket. Each entity has the same ID as from local checkouts, so you can try a portal on checkouts and switch later.

Start with [Build a portal from Backstage catalog files](/operators/catalog-files/). Then change the connector as shown here.

## Choose the host

In `seikika.yaml`, remove `root` from the connector's `config`. Add `host`, `token` and the settings of your host. Keep `paths`, `backstage` and `records` as they are.

### GitLab

```yaml
config:
  host: gitlab
  org: acme
  token: ${env:GITLAB_TOKEN}
  paths: [catalog-info.yaml]
  backstage: {deployment: default, orgFrom: [org]}
```

`org` is the full path of a group, such as `acme` or `acme/platform`. The connector reads the projects of the group and all its subgroups. For a server of your own, add `url: https://gitlab.acme.example`.

Several top-level groups need `groups: [payments, platform/tools]`. On your own server, `groups: ["*"]` reads every group that the token can see. With `groups`, `org` is only a label in record IDs, and each project has its full path as its name.

The least access is a token with the `read_api` scope and the Reporter role on the group. A group access token fits. Where your plan has none, use a personal access token of an account that exists for this.

### Azure DevOps

```yaml
config:
  host: azure-devops
  org: acme
  projects: [Payments]
  token: ${env:AZURE_DEVOPS_TOKEN}
  paths: [catalog-info.yaml]
  backstage: {deployment: default, orgFrom: [Payments/org]}
```

`org` is the organization. Leave out `projects` to read all of them. For Azure DevOps Server 2020 or later, add `url: https://devops.acme.example` and set `org` to the collection.

The least access is a personal access token of one organization with **Code (Read)**. For Azure DevOps Services you can use a service principal in Microsoft Entra in place of `token`. Add it to the organization with read access to the repositories:

```yaml
  tenantId: 11111111-2222-3333-4444-555555555555
  clientId: 66666666-7777-8888-9999-000000000000
  clientSecret: ${env:AZURE_CLIENT_SECRET}
```

Tokens that work in every organization [stop working on January 27, 2027](https://devblogs.microsoft.com/devops/retirement-of-global-personal-access-tokens-in-azure-devops).

### Bitbucket Cloud

```yaml
config:
  host: bitbucket-cloud
  org: acme
  token: ${env:BITBUCKET_TOKEN}
  paths: [catalog-info.yaml]
  backstage: {deployment: default, orgFrom: [org]}
```

`org` is the workspace. `projects: [PAY, WEB]` limits the read to those project keys.

A workspace access token with permission to read repositories needs nothing else. With an API token of an Atlassian account, also set `username` to the account's email. Its scope is `read:repository:bitbucket`.

### Bitbucket Data Center

```yaml
config:
  host: bitbucket-data-center
  url: https://bitbucket.acme.example
  org: acme
  token: ${env:BITBUCKET_TOKEN}
  paths: [catalog-info.yaml]
  backstage: {deployment: default, orgFrom: [PLAT/org]}
```

`org` is only a label in record IDs. `projects: [PAY]` limits the read to those project keys. Without it, the connector reads every project except personal ones. The least access is an HTTP access token with project read permission.

## Name and choose repositories

A repository's name goes in `orgFrom`, `repos` and `skipRepos`:

| Host | Name | Example |
|---|---|---|
| GitLab | Path below `org`, or the full path with `groups` | `payments/api` |
| Azure DevOps | Project, then repository | `Payments/api` |
| Bitbucket Cloud | Repository slug | `payments-api` |
| Bitbucket Data Center | Project key, then slug | `PAY/api` |

```yaml
  repos: ["payments/**", org]
  skipRepos: ["**/*-archive"]
  skipForks: true
```

`*` stops at a slash and `**` does not. The connector always leaves out archived repositories, disabled ones in Azure DevOps, and GitLab projects that are marked for deletion. When a repository leaves the list, its entities leave the catalog.

**Anyone who can create a repository in the group, organization or project can add entities.** Only the repositories in `orgFrom` can add groups and users.

## Check it before you serve

```sh
export GITLAB_TOKEN=paste-the-token-here
seikika connector records --portal portal --name catalog > records.ndjson
wc -l < records.ndjson
```

The command ends with an error when the host refuses the token or finds no group. A portal in the same situation keeps the entities it has.

## How changes arrive

Add `freshness` beside `records`, with a value for every kind:

```yaml
    freshness:
      backstage-component: 5m
      backstage-group: 5m
```

The portal reads again within that time. It does not receive webhooks. A read asks only for the newest commit of each repository, then for the files of repositories that have a new one:

| Host | Requests when nothing changed |
|---|---|
| GitLab | 1 for each 100 projects |
| Bitbucket Cloud | 1 for each 100 repositories |
| Azure DevOps | 1 for each repository, and 1 for each project named in `projects`, or 1 for all |
| Bitbucket Data Center | 1 for each repository, and 1 for each 1,000 |

The kinds that a portal reads within a minute share these requests. Two kinds of project cost more:

- A pattern in `paths`, such as `services/*/catalog-info.yaml`, lists all files under `services` after each push. A pattern that starts with `*` lists the whole repository. GitLab and Bitbucket Cloud list 100 files per request.
- With `documents`, the first read asks once for each page and image. Later reads ask only for those that changed, except on Bitbucket Data Center, which reads the documents of a changed repository again. What the connector remembers is lost when it restarts.

When a host limits requests, the connector waits up to a minute as the host asks. For a longer limit the read fails, the portal keeps what it has and tries again after the time the host gave. The connector remembers what it already read. Bitbucket Cloud allows [1,000 requests an hour](https://support.atlassian.com/bitbucket-cloud/docs/api-request-limits/) for most tokens, so choose a longer `freshness` there when you have many documents.

## Use a private certificate

If your server's certificate comes from your own authority, set `SSL_CERT_FILE` where the portal runs. It names a PEM file with that authority's certificate and any public ones that the portal still needs.

## When a read fails

| What you see | Why, and what to do |
|---|---|
| `the token was refused` | It is wrong, expired or revoked. On GitLab it may also lack the `read_api` scope |
| `no GitLab group acme, or the token cannot see it` | Check the full path, and that the token belongs to the group or a member of it |
| `the token may not read its files` | The token can see the project and not its code. Give it the Reporter role, or put the project in `skipRepos` |
| `the host lists no repository that the token may read` | The token works, and nothing is shared with it |
| `` `repos`, `skipRepos` and `skipForks` leave none `` | Compare the patterns with the names in [the table above](#name-and-choose-repositories) |
| `the host could not be reached` | The line ends with the cause, such as an unknown name or certificate |
| `its files are listed only in part` | The repository has more files than the connector lists. Name each descriptor file in `paths` |

## What was tested

The connector was tested on GitLab 19.6 with groups, tokens, removals, renames and GitLab's own request limit. On GitLab.com, Azure DevOps Services and Bitbucket Cloud it read public repositories without a token, and every file equaled a clone. Tokens for Azure DevOps and Bitbucket, private repositories there, Azure DevOps Server and Bitbucket Data Center were tested only against stand-ins. [Integration evidence](https://github.com/seikika/seikika/blob/main/docs/design/integration-evidence.md)

[All settings](/connectors/git-files/reference/) · [Show documentation in a portal](/operators/documentation/)
