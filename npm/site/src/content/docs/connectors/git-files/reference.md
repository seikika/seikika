---
title: Git files connector configuration
description: Settings, defaults, permissions and operating limits for the Git files connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. [Connector overview](/connectors/git-files/) · [Worked example](/connectors/git-files/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `org` | Required string | GitHub organization login, or what `host` says. Also supplies the organization in local external IDs. |
| `root` | Omitted | Local mode. Set to the directory containing one subdirectory per repository. Omit to read from a code host. In the Next edition, a running portal notices within seconds when a file it read changes, or a repository is added or removed. |
| `paths` | `[catalog-info.yaml]` | Exact descriptor paths relative to each repository root. With `backstage`, a path can hold `*` and `**`. |
| `splitKinds` | `false` | Enable to emit a record per supported document with a kind and name. The default emits the parsed descriptor as `catalog-info`. |
| `backstage` | Omitted | In the Next edition, emit the records of the [Backstage connector](/connectors/backstage/), including groups and users, in place of split mode. Set `deployment` to the label in entity IDs, `orgFrom` to the repositories that may define groups and users, and `uiUrl` to link to a Backstage that still runs. Without `orgFrom`, leave `backstage-group` and `backstage-user` out of `records`, or the read fails. [Build a portal from catalog files](https://seikika.com/next/operators/catalog-files/) |
| `files` | `[]` | In split mode or with `backstage`, emit `file` for each listed path found. Declare that kind as well. |
| `documents` | `false` | In the Next edition with split mode or `backstage`, emit `document` for the TechDocs pages, decision records and API definitions that descriptors point to. Declare that kind as well. [Show documentation](https://seikika.com/next/operators/documentation/) |
| `readmes` | `false` | In the Next edition with `documents`, also emit the `README.md` beside each descriptor that declares exactly one component. |
| `host` | `github` | In the Next edition, where to read when `root` is omitted: `github`, `gitlab`, `azure-devops`, `bitbucket-cloud` or `bitbucket-data-center`. [Settings for each host](#read-another-code-host) |
| `apiUrl` | `GITHUB_API_URL`, then `https://api.github.com` | GitHub REST API root when reading remote files. Other hosts use `url`. |
| `token` | Omitted | For GitHub, set `${env:GITHUB_TOKEN}`. Commands such as `seikika report` also use `GITHUB_TOKEN` when this is omitted. A running portal does not pass it to the connector. Secret reference for repository listing and file reads in remote mode. |

The two modes produce different IDs. A descriptor record uses `git:<org>/<repo>/<path>`. In split mode a descriptor adds `#<kind>:<name>`. Declare and map the kinds for the selected mode.

## Read a local catalog file

You need the Seikika CLI and `seikika-connector-git-files` at the same version. From the directory that contains your portal's `seikika.yaml`, create a sample catalog file inside a disposable checkout. Use the minimum manifest if you are starting with an empty directory. [Install a connector](/start/install/#install-a-connector) · [Minimum manifest](/operators/manifest/#minimum-manifest)

```bash
mkdir -p catalog/sample-service
cat > catalog/sample-service/catalog-info.yaml <<'YAML'
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: sample-service
spec:
  type: service
  lifecycle: experimental
  owner: platform
YAML
```

Add this entry to the `connectors` list. The connector looks for each path inside each repository directory under `root`.

```yaml
connectors:
  - name: git-files
    package: builtin:git-files
    runtime: in-image
    config:
      org: acme
      root: ./catalog
      paths: [catalog-info.yaml]
    records: [catalog-info]
```

From the same directory, read the records. A `catalog-info` record with the external ID `git:acme/sample-service/catalog-info.yaml` should contain the file's parsed YAML under `data.content`.

```bash
seikika connector records --portal . --name git-files
```

## Read GitHub files or split descriptors

To read from GitHub, remove `root`, set `org` to your organization, and set `token: ${env:GITHUB_TOKEN}` under `config`. Use a token that can list the repositories and read their contents. Set `apiUrl` to the instance's REST API root for GitHub Enterprise Server. [GitHub contents permissions](https://docs.github.com/en/rest/repos/contents#get-repository-content)

Set `splitKinds: true` to emit one record for each supported Backstage document in a YAML file. Declare `component`, `api`, `system`, `domain`, and `resource` in `records`. The connector skips every other kind, including `Group`, `User`, `Location` and `Template`. In the Next edition, its log names them, and the `backstage` setting reads groups and users. Set `files` to a list such as `[README.md]` in split mode and also declare `file` to get a presence record for each path the connector finds. A `file` record contains the repository, path, and `present: true`. [Manifest with record mappings](https://github.com/seikika/seikika/blob/main/examples/acme-live/seikika.yaml)

The connector can read a full snapshot and refresh records by external ID, except with `backstage`, where each read covers every file. In split mode, each descriptor ID ends in `#<kind>:<name>`, such as `#component:sample-service`.

## Read another code host

In the Next edition, `host` reads the same files from GitLab, Azure DevOps or Bitbucket. [Tokens, names and how changes arrive](https://seikika.com/next/operators/code-hosts/)

| Setting | Hosts | How to use it |
| --- | --- | --- |
| `org` | All | GitLab group path, Azure DevOps organization or collection, or Bitbucket Cloud workspace. On Bitbucket Data Center, and on GitLab with `groups`, only a label in record IDs. |
| `url` | GitLab, Azure DevOps, Bitbucket Data Center | Address of your server, with its path if it has one. Required for Bitbucket Data Center. The others default to the hosted service. |
| `groups` | GitLab | Several groups to read with their subgroups. `["*"]` reads every group the token can see and needs `url`. |
| `projects` | Azure DevOps, Bitbucket | Project names, or project keys on Bitbucket. The default is every project. |
| `repos`, `skipRepos` | All but GitHub | Repository names to read or leave out. `*` stops at a slash and `**` does not. |
| `skipForks` | All but GitHub | `true` leaves out forks. |
| `token` | All | Without it, commands use `GITLAB_TOKEN`, `AZURE_DEVOPS_TOKEN` or `BITBUCKET_TOKEN`, whichever belongs to `host`. |
| `username` | Bitbucket Cloud | Email of the Atlassian account whose API token you use. Omit it for an access token. |
| `tenantId`, `clientId`, `clientSecret` | Azure DevOps Services | Sign in as a Microsoft Entra service principal in place of `token`. |

## Troubleshoot missing records

- For a local read, check that each descriptor is under `<root>/<repo>/<path>` and the connector can read it. Use an absolute `root` when a deployment starts the connector from a different working directory.
- For a GitHub read, check the credential's repository access and look for the exact path on the default branch.
- If a split record is missing, check the document's `kind` and `metadata.name`. Check that the portal declares the record kind and maps it to an entity.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-git-files/src) · [Portal manifest](/operators/manifest/)
