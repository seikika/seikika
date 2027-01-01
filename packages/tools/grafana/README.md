# Grafana on a component’s page

Use this panel to see the dashboards tagged for a component, and its firing alerts. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `grafana-token`, the token of a service account with the Viewer role, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/grafana@REVISION
    with:
      url: https://grafana.example.com
```

3. Annotate a component with `grafana/dashboard-selector`: one tag. Add `grafana/alert-label-selector` with one label, as `name=value`, for the alerts.

```yaml
metadata:
  annotations:
    grafana/dashboard-selector: payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panels link its dashboards and list its firing alerts.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/grafana/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
