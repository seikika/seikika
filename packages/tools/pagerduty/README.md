# PagerDuty on a component’s page

Use this panel to see who is on call for a service, and its open incidents. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `pagerduty-token`, a read-only REST API key, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/pagerduty@REVISION
```

3. Annotate a component with `pagerduty.com/service-id`: the service’s ID.

```yaml
metadata:
  annotations:
    pagerduty.com/service-id: PABC123
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panels name who is on call and list open incidents. In the EU service region set `url: https://api.eu.pagerduty.com`.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/pagerduty/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
