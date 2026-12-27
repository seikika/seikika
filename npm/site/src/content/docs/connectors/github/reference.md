---
title: GitHub connector configuration
description: Settings, defaults, permissions and operating limits for the GitHub connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. [Connector overview](/connectors/github/) · [Worked example](/connectors/github/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `org` | Required string | Organization login, such as `acme`. |
| `apiUrl` | `GITHUB_API_URL`, then `https://api.github.com` | Set the REST root for Enterprise Server, including `/api/v3`. |
| `apiVersion` | `2022-11-28` | Version string sent in the REST request header. |
| `token` | Omitted | Set `${env:GITHUB_TOKEN}`. Commands such as `seikika report` also use `GITHUB_TOKEN` when this is omitted. A running portal does not pass it to the connector. Secret reference. A configured or environment token takes precedence over App authentication. |
| `appId` | Optional string | GitHub App ID. Set with a private key for installation authentication. |
| `privateKey` | Required with `appId`. Without it, `appId` has no effect | Secret reference to the App’s PEM private key. |
| `installationId` | Discover by organization | Set the installation ID as a string to skip discovery. |
| `inventory` | `true` | Use the default inventory of `repository`, `codeowners`, `installation`, and `app`. Set `false` for none or list the kinds you want. Declare the enabled kinds in `records`. |
| `actions` | Omitted | Object enabling workflow statistics. Include `workflow-runs` in the manifest’s record list. |
| `actions.repos` | Empty list | Repository names within the organization. Each listed repo contributes its workflows. |
| `actions.branch` | `main` | Select the branch whose runs count. |
| `actions.runs` | `50` | Window per workflow. Unsigned integer clamped to 1–100. |
| `templates` | Omitted | In the Next edition, an object that maps an action name to the template it creates a repository from. Include `repository-template` and `generated-repository` in the manifest's record list. |
| `templates.NAME.repository` | Required | Template repository, as `owner/name`. |
| `templates.NAME.ref` | Required | Branch, tag or commit to create from. A tag gives requesters a named version. |
| `templates.NAME.path` | Repository root | Directory of the template repository to copy. |
| `templates.NAME.visibility` | `private` | `private`, `internal` or `public`. |
| `templates.NAME.team.input` | Omitted | Action input that holds the slug of the team to give access. |
| `templates.NAME.team.permission` | `maintain` | `pull`, `triage`, `push`, `maintain` or `admin`. |
| `templates.NAME.template` | Omitted | Path of a Backstage template file. The action then runs that template, and `path`, `visibility` and `team` do not apply. `sources`, `owners`, `secrets`, `passwords`, `endpoints` and `actions` are its [settings](https://seikika.com/next/operators/backstage-templates/#fill-in-the-settings). |
| `gitlab`, `gitea`, `argocd`, `kubernetes` | Omitted | In the Next edition, the other places that Backstage templates may change. [Give access to other places](https://seikika.com/next/operators/backstage-templates/#give-access-to-other-places) |

## Connect an organization

You need the Seikika CLI and `seikika-connector-github` at the same version, an organization name, and a credential with access to the repositories you want to read. [Install a connector](/start/install/#install-a-connector)

The connector reads branch protection and direct administrators. For the collaborators endpoint, a user token needs an organization member with Write, Maintain, or Admin access to the repository. A fine-grained token needs repository Metadata read permission. Code owners also require repository Contents read permission. [GitHub collaborator permissions](https://docs.github.com/en/rest/collaborators/collaborators#list-repository-collaborators) · [GitHub contents permissions](https://docs.github.com/en/rest/repos/contents#get-repository-content)

Add this entry to the `connectors` list in your portal's `seikika.yaml`. Replace `acme` with your organization and provide `GITHUB_TOKEN` through the environment where you run Seikika.

```yaml
connectors:
  - name: github
    package: builtin:github
    runtime: in-image
    config:
      org: acme
      token: ${env:GITHUB_TOKEN}
      inventory: [repository, codeowners]
    records: [repository, codeowners]
```

GitHub.com uses `https://api.github.com` by default. For GitHub Enterprise Server, set `apiUrl` to your instance's REST API root, such as `https://github.example.com/api/v3`. Set `apiVersion` if your API requires a version other than the default `2022-11-28`.

To authenticate as a GitHub App, set `appId` as a string and supply `privateKey` through a secret reference. Remove `token` and leave `GITHUB_TOKEN` unset. The connector looks up the App installation on `org` and requests an installation access token. An explicit `installationId` overrides discovery. [Secret references](/operators/secrets/) · [GitHub App installation authentication](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/authenticating-as-a-github-app-installation)

## Check the records

From the portal directory, run these commands. Keep the connector binary on your `PATH` or set `SEIKIKA_CONNECTORS_DIR` to the directory that contains it.

```bash
seikika validate .
seikika connector records --portal . --name github
```

Look for a `repository` record with a known repository name. For a repository with a `CODEOWNERS` file, also look for `codeowners` and check one rule. The command prints newline-delimited JSON. In a running portal, map the fields to entities before looking them up in the catalog. [Catalog mappings with sample records](https://github.com/seikika/seikika/tree/main/examples/reference-portal)

| Record kind | Data it contains |
|---|---|
| `repository` | Repository ID, name, archive status, default branch protection, and direct administrators |
| `codeowners` | Repository name, file patterns, and their owners |
| `installation` | Installation ID, app slug, repository selection, and visible repositories |
| `app` | App slug, owner, and permissions |
| `workflow-runs` | `failRate`, `firstTryFailRate`, `rerunRate`, `failingStreak`, `medianSeconds` and `p90Seconds` per workflow and branch, for the first 100 workflows of a repository |
| `repository-template` | Action name, template repository, ref, and the commit the ref points to |
| `generated-repository` | Repository created from a template, with the template commit and the values it was created with |

On builds that advertise `repository-inventory`, you can select it explicitly in `inventory` and `records`. It returns the repository ID, current owner/name path, and web URL from the organization repository list. This inventory uses full resyncs and needs repository Metadata read access. [List organization repositories](https://docs.github.com/en/rest/repos/repos#list-organization-repositories)

Add `installation` and `app` to `records` when you want app data. Supply a GitHub App user access token for an organization owner. Listing organization installations requires read access to the organization's Administration permission. The connector also reads which repositories are accessible to the authenticated user for each installation. Check both endpoints with the token you plan to use. [Organization installations](https://docs.github.com/en/rest/orgs/orgs#list-app-installations-for-an-organization) · [Repositories accessible to a user access token](https://docs.github.com/en/rest/apps/installations#list-repositories-accessible-to-the-user-access-token)

To add run statistics, add `workflow-runs` to `records` and set `config.actions.repos` to a list of repository names within the organization. Set `branch` and `runs` inside `actions` to change the defaults of `main` and 50 recent runs per workflow. The connector accepts a window of 1 to 100 runs. Give the credential read access to Actions. [GitHub workflow run permissions](https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-workflow)

In the Next edition, set `templates` to let people create repositories. Follow [Create a service from a template](https://seikika.com/next/operators/create-service/). A full read of `generated-repository` makes one extra request for each repository in the organization.

## Troubleshoot a read

- For a `401` or `403`, check that the service can read the credential, that GitHub accepts it, and that it can reach every endpoint needed for the requested kinds.
- If a private repository is missing, check its visibility to the token or the GitHub App installation's repository selection.
- If a repository has no code owners record, check the default branch for `.github/CODEOWNERS`, `CODEOWNERS`, or `docs/CODEOWNERS`. The connector uses the first file it finds in that order.

The default inventory supports full reads and refresh by external ID. It also supports selector refresh for installations. To check the protocol without GitHub credentials, run the mock GitHub acceptance test. [Acceptance test](https://github.com/seikika/seikika/blob/main/scripts/m4-acceptance.sh)

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-github/src) · [Portal manifest](/operators/manifest/)
