---
title: Create a service from a template
description: Let developers create a repository from a versioned template, with a preview, an approval, and a catalog entry.
availability:
  requires: [repository-templates]
sidebar:
  order: 9
---

A new developer wants to start a service. Which template should they use? Who approves the repository, and who adds it to the catalog?

You can offer all three steps through one form. The developer previews the changes and requests approval. Once approved, the action creates the repository and registers the service with the version of the template it used.

This guide first runs the example against a practice GitHub on your machine, which needs no account. It then connects your own organization.

## Try it on your machine

You need a [Seikika source checkout](/start/install/#build-from-source) with the CLI and connectors built, and Node.js 24. The practice GitHub keeps everything in memory.

1. From the checkout root, install and start the practice GitHub. It serves an `acme` organization with two teams and a template tagged `v1.0.0`.

   ```bash
   npm --prefix scripts/github-emulate ci --ignore-scripts
   node examples/create-service/practice-github.mjs
   ```

2. In a second terminal at the checkout root, start the portal.

   ```bash
   export PATH="$PWD/target/debug:$PATH"
   export SEIKIKA_SECRET_GITHUB_TOKEN=practice-token
   export SEIKIKA_CONNECTOR_CONFIG_OVERRIDES='{"github":{"apiUrl":"http://127.0.0.1:4010"}}'
   seikika serve examples/create-service --listen 127.0.0.1:8080
   ```

3. Open `http://127.0.0.1:8080/report/?as=ann#actions`. On a loopback address the portal lets you choose who you are, so `as=ann` signs you in as Ann.
4. Enter the service name `ledger`, a description, and an owning team. Select **Preview action**. **Requested changes** lists the repository, its files, the template commit, and the team's access. Nothing exists yet.
5. Select **Submit for approval**, then **Open run details**. The run is **Awaiting approval**. Ann has no **Approve** button because nobody can approve their own request.
6. Copy the part of the address that starts with `#` and open it after `http://127.0.0.1:8080/report/?as=bob`. Bob selects **Approve**, then **Confirm approval**.
7. Return to Ann's page and wait for **Succeeded**. Select the target, `template:create-service`, and reload the page. The template lists `ledger`, and the `ledger` service shows its description, owner, and template version.

If the service name is taken, the preview lists a blocker and you cannot submit.

## Connect your organization

### Publish the template

Copy the contents of [`examples/create-service/template`](https://github.com/seikika/seikika/tree/main/examples/create-service/template) into a new repository in your organization, such as `service-template`. Replace `@acme` in `.github/CODEOWNERS` with your organization. Commit the files and push a `v1.0.0` tag.

The template is a small Node.js service with a test, a CI workflow, code owners, and a `catalog-info.yaml`. Replace it with the stack your teams use. A template can hold up to 200 files and 5 MiB.

### Create a credential

Use a GitHub App installed on the organization, or a token, with these permissions:

| Permission | Why |
|---|---|
| Repository administration: write | Create the repository and give the team access. GitHub also has a narrower permission to create repositories, which does not cover the team’s access. |
| Repository contents: write | Read the template and commit the files |
| Repository workflows: write | Commit files under `.github/workflows` |
| Organization members: read | Check that the team exists |

The connector’s requests were checked against GitHub’s published API description. No repository has been created on GitHub.com with these permissions yet, so make the first one a disposable service.

A GitHub App installed on selected repositories may be unable to write to a repository that did not exist when you chose them. Install it on all repositories, or test this first. This credential can change every repository it reaches, so keep it in your [secret store](/operators/secrets/).

### Configure the portal

Copy `seikika.yaml`, `tests/` and `fixtures/` from `examples/create-service` into a new directory, and change these values in `seikika.yaml`:

| Setting | Change it to |
|---|---|
| `config.org` | Your organization's login |
| `config.token` | A secret reference, or `appId` and `privateKey` for a GitHub App |
| `templates.create-service.repository` and `ref` | Your template repository and tag |
| `policies.serviceTeams` | The team slugs a requester can choose |
| `approval` | The people or groups who can approve |

The name under `templates` must match the action's name. See the [GitHub connector settings](/connectors/github/reference/#settings) for the rest.

Before you share the portal, set up [sign-in and access](/operators/access/) and [deploy it with Postgres](/operators/deploy/). An approval such as `['group:platform']` needs an authorization model that resolves the group's members. A person approves in the portal after signing in through a browser or an access proxy. An access token cannot approve, so a portal in `token` mode cannot offer actions that need approval.

Run `seikika validate .`, preview a service, and check the listed changes. For the first run, use a disposable service name and compare the repository with the preview.

## Write the template

Every action input is a value. Write `${{ values.name }}` in a file or a file path, and the connector replaces it with the input called `name`. This is the syntax a Backstage template skeleton uses for a plain value.

- The input `name` becomes the repository name, and `description` becomes its description.
- Other `${{ … }}` expressions, such as `${{ github.ref }}` in a workflow, are copied unchanged.
- Filters such as `${{ values.name | upper }}` are not supported. The preview reports the file as a blocker. Nunjucks blocks such as `{% if %}` are copied as text. To use a template from Backstage as it is, [import it](https://seikika.com/next/operators/backstage-templates/).
- Values are inserted as text. Restrict each input with a `pattern` so that it cannot break the file it lands in. The example forbids quotation marks in the description because the template writes it inside quotation marks. Before you use a value in a workflow file, restrict it to letters, digits and hyphens. GitHub Actions would evaluate an expression that a requester typed.
- The values are committed to the new repository. Never ask for a secret in the form.

## Release a new version

Push a new tag to the template repository, change `ref` in the portal's manifest, and redeploy the portal. A running portal does not notice the change. New requests then use the new version. Existing services keep the version they were created from, which the catalog shows as `templateVersion`.

If you move a tag while a request waits for approval, the run fails with `preview_stale` and creates nothing. The requester previews the new version and submits it again.

## Recover from a failed run

| Result | What to do |
|---|---|
| The preview lists a blocker | Fix the named input, template file, or permission, then preview again. |
| `failed`, and the error says the repository was created but is incomplete | Open the repository. Delete it, or finish it by hand, before you request the same name again. The connector never deletes a repository. |
| `failed` with a target condition that is still unmet | The repository exists, but the portal did not read it back in time. Check the connector's credential and that `.seikika-template.json` is on the default branch. |

`.seikika-template.json` records the template, the commit, and the values. If someone removes it, the service leaves the catalog at the next full read. Anyone who can push to the repository can edit it, so treat it as a record of origin and avoid basing permissions on it.

See [Define a self-service action](/operators/actions/) for inputs and approvals, and [Test and run an action](/users/actions/) for the requester's view.
