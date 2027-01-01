---
title: Federation connector configuration
description: Settings, modes, record shapes and likely failures for the Federation connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

The Federation connector ships separately. Releases up to 0.6.0 read the same settings with the Workspace connector. [Install a connector](/start/install/#install-a-connector) · [Connector overview](/connectors/federation/) · [Worked example](/connectors/federation/example/)

## Settings

The connector works in one of three modes. Set `githubOrg` to read an organization from GitHub, or set `portals` or `git` to read child portals as `portal` records. With `githubOrg` set, `portals` and `git` are ignored.

| Key | Default | What it does |
|---|---|---|
| `root` | `.` | The parent checkout, relative to where the command runs. Child globs and clone directories are relative to it. |
| `exclude` | `[]` | Globs removed from the walk for `portals`, whatever else matches them. |
| `portals` | `[]` | Globs, usually `*/.seikika/seikika.yaml`: one `portal` record per child portal manifest found in the checkout. `**` spans directories. |
| `git` | `[]` | `[{key, url, branch}]`: each repository is cloned into `<root>/<key>`, kept at its branch, and read as one `portal` record. Each read discards local changes and untracked files in that directory, so do not work in it. In release 0.23 and earlier, also set `portals: ["*/.seikika/seikika.yaml"]`, or nothing is read. `federation.children` writes this list for you. |
| `githubOrg` | unset | `{organization, publicOnly?, workflows?, reports?, token?, app?}`: one `federated-repo` record per repository on each visible default branch, read through the GitHub API without a checkout. It works with GitHub.com only. |

### Nested settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `git[].key`, `git[].url` | Required strings | Local child directory name and Git origin. |
| `git[].branch` | `main` | Branch to fetch into the child checkout. |
| `githubOrg.organization` | Required in this mode | Organization login. |
| `githubOrg.publicOnly` | `false` | Limit the inventory to public repositories. A private inventory needs authentication. |
| `githubOrg.workflows` | `false` | Also report one `federated-workflow` record per workflow, audited offline by `zizmor`, which must be on the path. |
| `githubOrg.reports` | `false` | Read each repository’s published child report, when it has one. |
| `githubOrg.token` | Existing GitHub credential | Token for organization discovery. Fallbacks are `GH_TOKEN`, `GITHUB_TOKEN` and the GitHub CLI. |
| `githubOrg.app.appId`, `githubOrg.app.privateKey` | Omitted | App ID string and PEM secret reference for installation authentication. Give the App Contents read access. |
| `githubOrg.app.installationId` | Discovered from the organization | String ID for a known installation. |

## Declare the connector

A parent portal that lists `federation.children` gets this connector without declaring it. Declare it yourself to inventory an organization:

```yaml
connectors:
  - name: github-org
    package: builtin:federation
    runtime: in-image
    config:
      githubOrg: {organization: acme, publicOnly: true}
    records: [federated-repo]
    refresh: {federated-repo: [external_ids]}
    freshness: {federated-repo: 1h}
```

Seikika passes a GitHub token only to a connector whose package is `builtin:federation`. For a hosted scanner, set `githubOrg.app` with `appId` and a `privateKey` secret reference, and install the App on the repositories to scan. [GitHub App deployment example](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers#publish-a-public-catalog)

## Read the records

| Kind | External ID | Data |
| --- | --- | --- |
| `portal` | `portal:<file>`, such as `portal:alpha/.seikika/seikika.yaml` | `key`, `name`, `title`, `owner`, `path`, `dir`, `file`, the `actions` and `scorecards` the child declares, its `packages`, `runner`, `acceptApprovalsFrom`, the `git` remote for a clone, and `error` when the child could not be read or cloned |
| `federated-repo` | `federated-repo:<owner>/<name>` | `name`, `repositoryUrl`, `sourceUrl` (pinned to the commit read), `defaultBranch`, `visibility`, `scanned`, `scanError`, `portalPresent`, `readme`, `readmeWords`, `readmeEntrypoint`, `license`, `licenseHasContent`, `codeowners` (path and rules), `owners` and `ownersOk` |
| `federated-workflow` | `federated-workflow:<owner>/<name>/<path>`, such as `federated-workflow:seikika/ready/.github/workflows/clean.yml` | `repository`, `path`, `title`, `sourceUrl`, `commit`, `visibility`, `audited`, `findings` (one `{rule, severity, line, message}` per `zizmor` finding) and `auditError` |

## Fix a likely failure

| Symptom | Cause and fix |
| --- | --- |
| A `portal` record has `error: "git clone: … could not read Username"` | The clone needs credentials. Use a URL the runner can read, or configure Git credentials for the host. |
| No `portal` records | Check `root` and the `portals` globs. Globs are relative to `root`. |
| `federated-repo` records have `scanned: false` | The token or App cannot read that repository. Grant Contents read access, or set `publicOnly: true`. |
| The connector exits with a GitHub authentication error | Set `githubOrg.token`, `GH_TOKEN` or `GITHUB_TOKEN`, sign in with the GitHub CLI, or configure `githubOrg.app`. |

To see what the connector reports, run `seikika connector records --portal . --name github-org` from the checkout.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-federation/src) · [Federate repository actions](/operators/federate-actions/) · [Portal manifest](/operators/manifest/)
