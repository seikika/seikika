# Argo CD on a component’s page

Use this panel to see the Argo CD applications that deploy a component, with their health and sync status. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

1. Store `argocd-token`, a token of an account that can read the applications, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/argocd@REVISION
connectors:
  - name: argocd
    package: builtin:argocd
    runtime: in-image
    config: {url: https://argocd.example.com, token: "${secret:argocd-token}"}
    records: [argocd-application, argocd-sync]
```

3. Annotate a component with `argocd/app-name`: the application’s name.
   `argocd/app-selector` takes one label of its applications instead, as `name=value`.

```yaml
metadata:
  annotations:
    argocd/app-name: payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel lists the application with its health and sync status.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/argocd/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
