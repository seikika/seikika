---
title: GitLab connector configuration
description: Settings, defaults, permissions and operating limits for the GitLab connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

[Connector overview](/connectors/gitlab/) · [Worked example](/connectors/gitlab/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `group` | Required string | Full group path without a leading slash. Includes descendants. |
| `url` | `https://gitlab.com` | Instance base URL for a self-managed installation. |
| `apiUrl` | Instance URL plus `/api/v4` | Override the API root when a proxy exposes it elsewhere. |
| `token` | Omitted | Set `${env:GITLAB_TOKEN}`. Commands such as `seikika report` also use `GITLAB_TOKEN` when this is omitted. A running portal does not pass it to the connector. Supply a secret reference to a token with `read_api` and visibility of the group. |
| `minAccess` | `30` (Developer) | Minimum numeric access level for a direct member to appear in the group’s members list. |
| `ciLint` | `false` | Requires an explicit `url` or `apiUrl` and an authenticated token. Enable it to check each active, group-owned project's CI configuration at its default branch commit, including projects in subgroups. |
| `templates` | Omitted | In the Next edition, an object that maps an action name to a Backstage template in a project of this GitLab, with `repository`, `ref` and `template`. The token needs the `api` scope. [Bring your Backstage templates](https://seikika.com/next/operators/backstage-templates/) |
| `gitea`, `argocd`, `kubernetes` | Omitted | In the Next edition, the other places that those templates may change. [Give access to other places](https://seikika.com/next/operators/backstage-templates/#give-access-to-other-places) |
| `kinds` | `[group, project]` | Select the record kinds this instance advertises and reads. Declare the same kinds in `records`. |

## Connect a group

You need the Seikika CLI and `seikika-connector-gitlab` at the same version. Use a GitLab token with the `read_api` scope and access to the group and its projects. [Install a connector](/start/install/#install-a-connector) · [GitLab token scopes](https://docs.gitlab.com/user/profile/personal_access_tokens/#personal-access-token-scopes)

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
| `project` | Numeric ID, full project path, namespace, name, default branch and web URL |

The members list includes active direct members at Developer access or higher by default. The access map also preserves the numeric levels of active direct members below the threshold. Set `config.minAccess` to a different GitLab numeric access level if your portal needs it. To represent inherited membership, map the parent relationship in your portal. The connector can resync both kinds and refresh by external ID. [GitLab group member API](https://docs.gitlab.com/api/group_members/) · [Group mapping in a working portal](https://github.com/seikika/seikika/blob/main/examples/federated-actions/gitlab-org/seikika.yaml)

A full read lists active projects only, so an archived project leaves the catalog. Projects shared with the group are included unless `ciLint` is on. In the Next edition, a refresh of a single project or group follows the same rules. Up to 0.20 it can also report an archived project, or one outside the group, until the next full read.

With `ciLint` enabled, each project also has `ciLint.revision`, a nullable Boolean `ciLint.valid` and a `ciLint.diagnostics` list. A branch or lint read failure leaves the verdict null. Use the recorded diagnostic to distinguish missing access and API failures from an invalid configuration. [Operator examples](/examples/) · [CI Lint API](https://docs.gitlab.com/api/lint/)

## Troubleshoot a read

- If the group lookup fails, verify the full group path, the instance URL, and the token's access to the group.
- If a user is missing from a subgroup record, check their direct membership and their access level. For inherited members, check your parent mapping.
- If the records appear but catalog entities are missing, check the `kinds` mappings for the `gitlab/group` and `gitlab/project` sources you intend to use.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-gitlab/src) · [Portal manifest](/operators/manifest/)
