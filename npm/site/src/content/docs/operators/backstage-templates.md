---
title: Bring your Backstage templates
description: Run existing Backstage software templates as previewed actions in Seikika, without changing the template files.
availability:
  requires: [backstage-templates]
sidebar:
  order: 10
---

Seikika can run a Backstage software template from the repository it already lives in. The template file and its skeleton stay as they are, so Backstage can keep using them while you compare. People get the same form, see every change before they confirm it, and find the new repository in the catalog.

This works for templates that publish to GitHub or GitHub Enterprise Server. Templates that publish to GitLab, Gitea, Azure DevOps or Bitbucket need one of the replacements described in [Replace a step](#replace-a-step).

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

For GitHub Enterprise Server, the host comes from the `origin` remote or the portal. Name it with `--host` when neither has it.

For a new portal, save the output as `seikika.yaml` in its own directory. Set the credential described in [Create a service from a template](/operators/create-service/#create-a-credential), then check and start it:

```bash
seikika validate .
export SEIKIKA_SECRET_GITHUB_TOKEN="$(gh auth token)"
seikika serve .
```

The imported actions have no approval rule, like templates in Backstage. Add [`approval`](/operators/actions/) to the ones that need one. Limit who can see and run them with [sign-in and access](/operators/access/).

To try this without a GitHub account, use the [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-templates).

## What happens in a run

A preview goes through every step in memory. It lists each repository, commit, pull request, permission and other change that the template would make, and makes none of them. It does send the reads: `GET` requests and catalog lookups, because later steps use the answers. The run goes through the template again at the same commit and compares the changes with the confirmed ones before it makes any. It then checks each change once more, and stops at one that differs from the preview.

These differ from Backstage:

| Subject | In Seikika |
|---|---|
| Access | Steps use the connector's credential. A template's `token` input is ignored, with a warning. The run records who asked. |
| Undeclared inputs | An input that an action does not have, such as `allowedHosts` on `publish:github`, gives a warning. Current Backstage releases refuse it. |
| Origin | A new repository also holds `.seikika-template.json`, with the template, its commit and the answers. The catalog reads it. |
| `github:repo:push` | It can push only to a repository that the same run created. |
| `.gitignore` | Files are left out by Git's own rules. |
| `catalog:register` | It has no effect of its own. The catalog lists the repository from its marker file, or from your [catalog files](/operators/catalog-files/). |
| The person | `user.entity` holds only the person's name. Other fields of their catalog entity are empty. |
| Results | Links with a `url` and the texts of `output` show on the run page. Markdown in a text is not formatted, and a link with only an `entityRef` is left out. |
| Fields people cannot change | A hidden, read-only or disabled field is not in the form. The template always gets its default. |
| Answers from other services | A preview does not know what a `POST`, `PUT`, `PATCH` or `DELETE` request will answer. A run stops when a later change depends on that answer. |
| Limits | One run reads at most 1,000 files and 20 MiB, holds 5,000 files and 64 MiB, publishes files 100 times, repeats steps 1,000 times, computes for a minute and waits for 5 minutes. |
| Time and random choices | The clock stands still for a day, and the same request makes the same random choices. A preview would not match its run otherwise. Do not generate passwords in a template. |

A run that fails halfway lists the changes it already made, also when only a part of one was made. It does not undo them.

## Fill in the settings

Each template is an entry of the GitHub connector's `templates`. The import writes the entry and lists the values that you need to supply.

```yaml
templates:
  node-service: # the name of the action
    repository: acme/software-templates
    ref: main
    template: templates/node-service/template.yaml
    sources: [acme/skeletons]
    owners: [acme-labs]
    secrets: {REGISTRY_KEY: "${secret:registry-key}"}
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
| `owners` | A step changes repositories outside the connector's `org`. |
| `secrets` | A step reads `secrets.NAME`. The value comes from your [secret store](/operators/secrets/), and previews, logs, results and workflow inputs show `***` in its place. |
| `endpoints` | A step uses `http:backstage:request` or `catalog:fetch`. Seikika sends a request only to an address listed here. The headers you set win over the template's, and it cannot set `Host`. |
| `actions` | A step needs a replacement. |

A template can change every repository its connector's credential reaches in `org` and `owners`. Review changes to the template repository as you would review code, and point `ref` at a tag if you want to approve each version.

## Replace a step

Seikika does not run Backstage's action plugins or your own scaffolder actions. Under `actions`, give each one a replacement:

- `skip` leaves the step out. Later steps find none of its outputs.
- `{workflow: "acme/automation/.github/workflows/argocd.yml@main"}` starts that GitHub Actions workflow. It receives the inputs `action`, `step` and `input`, where `input` is the step's rendered input as JSON. The run does not wait for the workflow, and later steps find none of its outputs.

A workflow for an Argo CD step can start like this:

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
      APP: ${{ fromJSON(inputs.input).appName }}
    steps:
      - run: argocd app create "$APP"
```

Read the values through `env`, as shown. A value placed directly in `run` could carry a command.

These also need a change to the template: `secrets` on `publish:github` and `github:environment:create`, `forceFork` on a pull request, and `fetch:cookiecutter`.

## Compare before you switch

Run a template once in Backstage and once in Seikika with the same answers and two repository names, then compare the repositories with `git diff --no-index`. Look at the settings of the repositories too, such as branch protection. Both can stay available until your teams have moved.
