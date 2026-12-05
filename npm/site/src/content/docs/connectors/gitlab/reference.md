---
title: GitLab connector configuration
description: Settings, defaults, permissions and operating limits for the GitLab connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. These settings describe the 0.2 source track. [Connector overview](/connectors/gitlab/) · [Worked example](/connectors/gitlab/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `group` | Required string | Full group path without a leading slash. Includes descendants. |
| `url` | `https://gitlab.com` | Instance base URL for a self-managed installation. |
| `apiUrl` | Instance URL plus `/api/v4` | Override the API root when a proxy exposes it elsewhere. |
| `token` | `GITLAB_TOKEN`, if set | Supply a secret reference to a token with `read_api` and visibility of the group. |
| `minAccess` | `30` (Developer) | Minimum numeric access level for a direct member to appear in the group’s members list. |
| `ciLint` | `false` | Requires an explicit `url` or `apiUrl` and an authenticated token. Enable it to check each active, group-owned project's CI configuration at its default branch commit, including projects in subgroups. |
| `repository` | Unset | Read each project's default branch and its latest finished pipeline through the API, with no clone. Keys: `units` (marker file names, such as `package.json`), `packages`, `files` and `read` (globs over the tree), `counts` (`{name: regex}` over the files matching `read`) and `artifacts` (`[{path, parse}]`, `parse` one of `eslint`, `codequality`, `sarif`, `print-config`; `{unit}` in a path stands for each package directory). |

## Connect a group

You need the Seikika CLI and `seikika-connector-gitlab` from the same 0.2 source revision. Use a GitLab token with the `read_api` scope and access to the group and its projects. [Install a connector](/start/install/#build-from-source) · [GitLab token scopes](https://docs.gitlab.com/user/profile/personal_access_tokens/#personal-access-token-scopes)

Add this entry to the `connectors` list in your portal's `seikika.yaml`. Replace `acme` with the full group path, such as `acme/platform`. Make `GITLAB_TOKEN` available in the environment where you run Seikika.

```yaml
connectors:
  - name: gitlab
    package: builtin:gitlab
    runtime: in-image
    config:
      group: acme
      token: ${env:GITLAB_TOKEN}
    records: [group, project]
```

The connector defaults to GitLab.com. For a self-managed instance, set `config.url` to its base URL. The API root defaults to that URL plus `/api/v4`. Override it with `config.apiUrl` when needed.

## Check the records

From the portal directory, run these commands with the connector on your `PATH`.

```bash
seikika validate .
seikika connector records --portal . --name gitlab
```

Look for a `group` record with an ID such as `gitlab:group/acme`. Check the `members` list for a direct member you expect to see. Look for a known project by its path in a `project` record.

| Record kind | Data it contains |
|---|---|
| `group` | Full group path, name, parent path for a subgroup, direct member usernames, and access levels |
| `project` | Numeric ID, full project path, namespace, name, default branch, archive status and web URL |

The members list includes active direct members at Developer access or higher by default. The access map also preserves the numeric levels of active direct members below the threshold. Set `config.minAccess` to a different GitLab numeric access level if your portal needs it. To represent inherited membership, map the parent relationship in your portal. The connector can resync both kinds and refresh by external ID. [GitLab group member API](https://docs.gitlab.com/api/group_members/) · [Group mapping in a working portal](https://github.com/seikika/seikika/blob/main/examples/federated-actions/gitlab-org/seikika.yaml)

With `repository` set, each `project` record also has `repositoryStatus` (`read`, `empty`, or `error` with `repositoryError` when the token cannot read it), `revision`, `units` and `pipeline` (its id, commit, status, and whether it ran on the current commit). Declare the kinds you use among these:

| Record kind | Data it contains |
|---|---|
| `package-json` | Each `packages` match: name, `requirements` (`name@range`), `unit`, `unitAndBelow` |
| `file` | Each `files` match: `unit`, `unitAndBelow`, and `counts` for files matching `read` |
| `ci-job` | Each job of the latest pipeline: status, `allowFailure`, stage, commit, `current` |
| `lint` | Each linter report a job kept, rolled up per package: errors and warnings, top rules, worst files, `allowFailure`, `current`, and the `curl` command that fetches the artifact |
| `lint-config` | Each printed configuration a job kept: `rulesOn`, `rulesOff`, per package |

A report's paths are read first in the artifact's own directory, as a job that ran there prints them, then as the repository file they end with. A report that cannot be read, or with findings in files the commit does not hold, gives each package it covers a `lint` record with `error` instead of counts, so no package passes on a result it did not get. A `[skip ci]` commit's pipeline is listed by GitLab as finished, but runs no job; the connector reads the pipeline before it. [Pipelines API](https://docs.gitlab.com/api/pipelines/) · [Jobs API](https://docs.gitlab.com/api/jobs/) · [Front-end lint package](/packages/frontend-lint/)

With `ciLint` enabled, each project also has `ciLint.revision`, a nullable Boolean `ciLint.valid` and a `ciLint.diagnostics` list. A branch or lint read failure leaves the verdict null. Use the recorded diagnostic to distinguish missing access and API failures from an invalid configuration. [Operator examples](/examples/) · [CI Lint API](https://docs.gitlab.com/api/lint/)

## Troubleshoot a read

- If the group lookup fails, verify the full group path, the instance URL, and the token's access to the group.
- If a user is missing from a subgroup record, check their direct membership and their access level. For inherited members, check your parent mapping.
- If the records appear but catalog entities are missing, check the `kinds` mappings for the `gitlab/group` and `gitlab/project` sources you intend to use.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-gitlab/src) · [Portal manifest](/operators/manifest/)
