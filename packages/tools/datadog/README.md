# Datadog on a component’s page

Use this panel to see the Datadog monitors of a component that are not OK. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `datadog-api-key`, an API key, and `datadog-application-key`, an application key with the `monitors_read` scope, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/datadog@REVISION
    with:
      url: https://api.datadoghq.eu
      web: https://app.datadoghq.eu
```

3. Annotate a component with `datadoghq.com/monitor-tag`: a tag that its monitors have. Backstage’s plugin embeds a dashboard and has no such annotation, so add this one.

```yaml
metadata:
  annotations:
    datadoghq.com/monitor-tag: service:payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel lists each monitor with that tag that is not OK.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/datadog/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `select` and monitors with the component tag.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika validate packages/tools/datadog/tests` to check the include.
Run `scripts/tool-panels-acceptance.sh` for behavior. The include alone has no assertions.
This check covers Datadog OpenAPI monitor fixtures. Verify other provider versions separately.
A missing tag can hide monitors. The panel does not check other tags.
A failed request leaves the panel state unknown. Check credentials and the entity selector before treating an empty result as healthy.
