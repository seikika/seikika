---
title: Bring your Backstage templates
description: Run existing Backstage software templates as previewed actions in Seikika, without changing the template files.
availability:
  requires: [backstage-templates]
sidebar:
  order: 10
---

Seikika can run a Backstage software template from the repository it already lives in. The template file and its skeleton stay as they are, so Backstage can keep using them while you compare. People get the same form, see every change before they confirm it, and find the new repository in the catalog.

Templates can live in GitHub, GitHub Enterprise Server or GitLab. Their steps can change these places:

| Place | Steps |
|---|---|
| GitHub | The actions of Backstage's GitHub module, with the limits in [Replace a step](#replace-a-step) |
| GitLab | `publish:gitlab`, `publish:gitlab:merge-request`, `gitlab:repo:push`, `gitlab:group:ensureExists`, `gitlab:projectVariable:create`, `gitlab:issues:create`, `gitlab:pipeline:trigger` |
| Gitea | `publish:gitea` |
| Argo CD | `argocd:create-resources`, `cnoe:create-argocd-app` |
| Kubernetes | `kubernetes:apply`, `cnoe:kubernetes:apply`, `kube:apply` |

Templates that publish to Azure DevOps or Bitbucket need one of the replacements described in [Replace a step](#replace-a-step).

## Import the templates

Run the import in a checkout of the repository that holds the templates. It reads the files and changes nothing.

```bash
seikika template import ./templates --ref main > /tmp/portal.yaml
```

The new portal's manifest is in the output file. The terminal lists each template and what to check:

```text
node-service (templates/node-service/template.yaml): runs unchanged
  note: owner: picks a catalog entity (Group). People type its reference…
```

| Result | Meaning |
|---|---|
| `runs unchanged` | The template needs no edit. A `note` explains a difference in the form or the run. |
| `check the points below` | It runs after you fill in a setting, or a field became simpler than in Backstage. |
| `needs something that is not supported` | A step needs a replacement. The command exits with status 1. |

To add templates to a portal you already have, name it with `--portal DIR`. The command then prints only the missing parts, leaves out templates that the portal has, and gives a new name to one whose name is taken. Entity pickers suggest entities of the kinds in that portal. Merge each part into the manifest yourself.

For GitHub Enterprise Server or a GitLab of your own, the host comes from the `origin` remote or the portal. Name it with `--host` when neither has it.

For a new portal, save the output as `seikika.yaml` in its own directory. For templates on GitHub, set the credential described in [Create a service from a template](/operators/create-service/#create-a-credential), then check and start it:

```bash
seikika validate .
export SEIKIKA_SECRET_GITHUB_TOKEN="$(gh auth token)"
seikika serve .
```

The imported actions have no approval rule, like templates in Backstage. Add [`approval`](/operators/actions/) to the ones that need one. Limit who can see and run them with [sign-in and access](/operators/access/).

For templates on GitLab, set `SEIKIKA_SECRET_GITLAB_TOKEN` instead. Use a [group access token](https://docs.gitlab.com/user/group/settings/group_access_tokens/) with the `api` scope and the Maintainer role in the group that the templates may change. A step that sets `ownerUsername` needs the Owner role.

To try this without a GitHub account, use the [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-templates).

## What happens in a run

A preview goes through every step in memory. It lists each repository, commit, pull request, permission and other change that the template would make, and makes none of them. It does send the reads: `GET` requests and catalog lookups, because later steps use the answers. The run goes through the template again at the same commit and compares the changes with the confirmed ones before it makes any. It then checks each change once more, and stops at one that differs from the preview.

These differ from Backstage:

| Subject | In Seikika |
|---|---|
| Access | Steps use the connector's credential. A template's `token` input is ignored, with a warning. The run records who asked. |
| Undeclared inputs | An input that an action does not have, such as `allowedHosts` on `publish:github`, gives a warning. Current Backstage releases refuse it. |
| Origin | A new repository also holds `.seikika-template.json`, with the template, its commit and the answers. The catalog reads it. |
| Names with a meaning for everyone | The preview stops at a new repository that would become the profile or website of a whole organization or group: `.github`, `.github-private` and `OWNER.github.io` on GitHub, `gitlab-profile` and `OWNER.gitlab.io` on GitLab, `.profile` and `.profile-private` on Gitea. On your own GitLab server, a name that could be the group's Pages site gives a warning. |
| `github:repo:push` | It can push only to a repository that the same run created. |
| GitLab files | A merge request sends only the files that differ from its target branch. The default branch of a new project is `master`, as in Backstage, unless the step names one. |
| Argo CD | An application or project that already exists stays as it is. With other settings than the template's, it stops the preview. |
| Kubernetes | The cluster checks each object in the preview. Seikika uses [server-side apply](https://kubernetes.io/docs/reference/using-api/server-side-apply/) and takes over the fields that `kubectl apply` set. The values of a `Secret` show as `***`. |
| `.gitignore` | Files are left out by Git's own rules. |
| `catalog:register` | It has no effect of its own. The catalog lists the repository from its marker file, or from your [catalog files](/operators/catalog-files/). |
| The person | `user.entity` holds only the person's name. Other fields of their catalog entity are empty. |
| Results | Links with a `url` and the texts of `output` show on the run page. Markdown in a text is not formatted, and a link with only an `entityRef` is left out. |
| Fields people cannot change | A hidden, read-only or disabled field is not in the form. The template always gets its default. |
| Answers from other services | A preview does not know what a `POST`, `PUT`, `PATCH` or `DELETE` request will answer. A run stops when a later change depends on that answer. |
| Limits | One run reads at most 1,000 files and 20 MiB, holds 5,000 files and 64 MiB, publishes files 100 times, repeats steps 1,000 times, computes for a minute and waits for 5 minutes. |
| Lost answers | When a service gives no clear answer to a change, the run stops and lists that change with `it is not known whether this was made`. Look at the service before you run the template again. |
| Time and random choices | The clock stands still for a day, and the same request makes the same random choices. A preview would not match its run otherwise. Do not generate passwords in a template. |

A run that fails halfway lists the changes it already made, also when only a part of one was made. It does not undo them.

## Fill in the settings

Each template is an entry of `templates` in the GitHub or GitLab connector's settings. The import writes the entry and lists the values that you need to supply.

```yaml
templates:
  node-service: # the name of the action
    repository: acme/software-templates
    ref: main
    template: templates/node-service/template.yaml
    sources: [acme/skeletons]
    owners: [acme-labs]
    secrets: {REGISTRY_KEY: "${secret:template-node-service-registry-key}"}
    passwords: {databasePassword: "${secret:template-node-service-databasepassword}"}
    endpoints:
      /api/proxy/billing:
        url: https://billing.example.com/v1
        headers: {Authorization: "Bearer ${secret:billing-token}"}
      /api/catalog: {url: https://backstage.example.com/api/catalog}
    actions:
      acme:announce: skip
```

| Setting | Use it when |
|---|---|
| `sources` | A step fetches files from another repository. Use `owner/name` or `owner/*`. |
| `owners` | A step changes repositories outside the connector's `org` or `group`. Put the host first for another place, such as `gitea.example.com:3000/acme`. |
| `secrets` | A step reads `secrets.NAME`. The value comes from your [secret store](/operators/secrets/), and previews, logs, results and workflow inputs show `***` in its place. |
| `passwords` | The form has a password field. People are not asked for it, because an answer would be stored with the run. Every run uses the value that you set here. |
| `endpoints` | A step uses `http:backstage:request` or `catalog:fetch`. Seikika sends a request only to an address listed here. The headers you set win over the template's, and it cannot set `Host`. |
| `actions` | A step needs a replacement. |

A template can change every repository its connector's credential reaches in `org` and `owners`. Review changes to the template repository as you would review code, and point `ref` at a tag if you want to approve each version.

The import names each secret after its template. Do not point one at the connector's own token: whoever can edit the template can use its secrets.

## Give access to other places

A template on GitHub can publish to GitLab, and any template can use Gitea, Argo CD or Kubernetes. Give the connector access beside `templates`. The import writes these entries for the places that your templates use.

```yaml
config:
  org: acme
  token: ${secret:github-token}
  gitlab:
    url: https://gitlab.example.com # https://gitlab.com when you leave it out
    group: acme/platform
    token: ${secret:gitlab-token}
  gitea:
    url: https://gitea.example.com
    org: platform
    token: ${secret:gitea-token}
  argocd:
    main: # what templates call it in argoInstance
      url: https://argocd.example.com
      token: ${secret:argocd-main-token}
  kubernetes:
    main: # what templates call it in clusterName
      url: https://cluster.example.com:6443
      token: ${secret:kubernetes-main-token}
      namespaces: [previews]
  templates: {}
```

| Setting | What it limits |
|---|---|
| `gitlab.group`, `gitea.org` | Templates change only this group, with its subgroups, or this organization. A template's `owners` adds more. |
| `argocd.NAME.projectSettings` | Adds `clusterResourceBlacklist`, `clusterResourceWhitelist`, `namespaceResourceBlacklist` or `namespaceResourceWhitelist` to each project that a template creates. |
| `kubernetes.NAME.namespaces` | Templates change objects only in these namespaces, and none that belong to the whole cluster. Without it, the token's own permissions are the only limit. |

Each `gitea`, `argocd` and `kubernetes` entry takes `ca`, a PEM certificate, when the service has a certificate authority of its own. Without `clusterName` a step uses the only cluster, or the one called `main`.

Use a token with few permissions. For Kubernetes, bind a [service account](https://kubernetes.io/docs/reference/access-authn-authz/rbac/) to a role in the namespaces that templates fill. For Argo CD, use a [local account](https://argo-cd.readthedocs.io/en/stable/operator-manual/user-management/) that can `get` and `create` applications and projects. The preview stops when Argo CD or the cluster says that the token may not make a change.

One manifest can hold at most 100 objects. A manifest that defines a new resource type and also uses it stops in the preview, because the cluster does not know the type yet. Install the type before you run the template.

## Replace a step

Seikika does not run Backstage's action plugins or your own scaffolder actions. Under `actions`, give each one a replacement:

- `skip` leaves the step out. Later steps find none of its outputs.
- `{workflow: "acme/automation/.github/workflows/argocd.yml@main"}` starts that GitHub Actions workflow. It receives the inputs `action`, `step` and `input`, where `input` is the step's rendered input as JSON. The run does not wait for the workflow, and later steps find none of its outputs.
- `{pipeline: "acme/automation@main"}` starts a pipeline of that GitLab project. It receives the variables `SEIKIKA_ACTION`, `SEIKIKA_STEP` and `SEIKIKA_INPUT`, with the same contents.

A workflow for a step that creates a database can start like this:

```yaml
on:
  workflow_dispatch:
    inputs:
      action: {required: true}
      step: {required: true}
      input: {required: true}
jobs:
  create:
    runs-on: ubuntu-latest
    env:
      NAME: ${{ fromJSON(inputs.input).name }}
    steps:
      - run: ./create-database.sh "$NAME"
```

Read the values through `env`, as shown. A value placed directly in `run` could carry a command.

These also need a change to the template: `forceFork` on a pull request, `fetch:cookiecutter`, and the inputs of the GitLab and Kubernetes steps that would use a person's own token or kubeconfig.

## Compare before you switch

Run a template once in Backstage and once in Seikika with the same answers and two repository names, then compare the repositories with `git diff --no-index`. Look at the settings of the repositories too, such as branch protection. Both can stay available until your teams have moved.
