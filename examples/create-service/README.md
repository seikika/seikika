# Create a service from a template

A portal with one self-service action. A developer names a service, previews the repository it would
create, and submits the request. Another person approves it. The GitHub connector creates the
repository, and the run succeeds once the service is in the catalog.

[Create a service from a template](https://seikika.com/operators/create-service/) is the guide,
including the setup for a real GitHub organization.

| File | What it is |
|---|---|
| [seikika.yaml](seikika.yaml) | The portal: the connector's template, the catalog kinds and the action |
| [template/](template/README.md) | The service template: copy it into a repository in your organization and tag it |
| [practice-github.mjs](practice-github.mjs) | A practice GitHub on your machine, with the template already published |
| [acceptance.mjs](acceptance.mjs) | The check: the whole path through a served portal, over HTTP and in Chromium |

## Check it

From the repository root, with the CLI and connectors built and Node 24 installed:

```sh
seikika validate examples/create-service
seikika test examples/create-service
npm --prefix scripts/github-emulate ci --ignore-scripts
node examples/create-service/acceptance.mjs
```

Add `--browser` to walk the guide in Chromium. That needs the root `pnpm install`.

The practice GitHub is [Emulate](https://github.com/vercel-labs/emulate). It checks the requests the
connector sends, but it is not GitHub: it does not enforce organization policies, rate limits or the
permissions of a GitHub App.

Design: [federated actions, story S8](../../docs/design/federated-actions.md).
