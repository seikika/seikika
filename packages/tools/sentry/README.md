# Sentry on a component’s page

Use this panel to see a project’s unresolved issues of the last 14 days. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `sentry-token`, a token with the `event:read` scope, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/sentry@REVISION
    with:
      organization: acme
```

3. Annotate a component with `sentry.io/project-slug`: the project’s slug, without the organization.

```yaml
metadata:
  annotations:
    sentry.io/project-slug: payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel lists its unresolved issues.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/sentry/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
