# Azure DevOps on a component’s page

Use this panel to see a repository’s latest Azure Pipelines builds and its active pull requests. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `azure-devops-token`, a personal access token that can read builds and code, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/azure-devops@REVISION
    with:
      url: https://dev.azure.com/example
```

3. Annotate a component with `dev.azure.com/project-repo`: `project/repository`.
   To show single pipelines, set `dev.azure.com/project` and `dev.azure.com/build-definition`: their names.

```yaml
metadata:
  annotations:
    dev.azure.com/project-repo: shop/payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panels list its latest builds and active pull requests.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/azure-devops/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
