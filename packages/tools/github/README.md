# GitHub on a component’s page

Use this panel to see a repository’s latest Actions runs, the latest run of each workflow on its default branch, open pull requests and releases. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `github-token`, a token that can read Actions, contents and pull requests, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/github@REVISION
```

3. Annotate a component with `github.com/project-slug`: `owner/repository`.

```yaml
metadata:
  annotations:
    github.com/project-slug: acme/payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panels list its latest runs, open pull requests and releases.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/github/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
