# Run a Backstage template

A portal made from an existing Backstage software template. The template in
[templates/](templates/node-service/template.yaml) is an ordinary Backstage template with conditional
fields, an owner picker, a repository picker and a skeleton with expressions. Seikika runs it as it is.

[Bring your Backstage templates](https://seikika.com/next/operators/backstage-templates/) is the guide.

| File | What it is |
|---|---|
| [templates/](templates/node-service/template.yaml) | The Backstage template and its files |
| [seikika.yaml](seikika.yaml) | The portal that `seikika template import` writes for it |
| [acceptance.mjs](acceptance.mjs) | The check: import, preview, new repository and catalog entry |

## Check it

You need a source checkout with the CLI and connectors built, and Node 24. From the repository root:

```sh
npm --prefix scripts/github-emulate ci --ignore-scripts
node examples/backstage-templates/acceptance.mjs
```

Add `--browser` to fill in the form in Chromium. That needs the root `pnpm install`.

The [practice GitHub](../create-service/README.md#check-it) is on your machine. It checks the requests
that the connector sends, but it is not GitHub.
