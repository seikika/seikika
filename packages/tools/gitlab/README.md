# GitLab on a component’s page

Use this panel to see a project’s latest pipelines and open merge requests. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `gitlab-token`, an access token with the `read_api` scope, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/gitlab@REVISION
    with:
      url: https://gitlab.example.com
```

3. Annotate a component with `gitlab.com/project-slug`: the project’s path. `gitlab.com/project-id` with its number works too.

```yaml
metadata:
  annotations:
    gitlab.com/project-slug: shop/payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panels list its latest pipelines and open merge requests.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/gitlab/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `select` and GitLab merge requests and pipelines.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika validate packages/tools/gitlab/tests` to check the include.
Run `scripts/tool-panels-acceptance.sh` for behavior. The include alone has no assertions.
This check covers GitLab API responses recorded 2026-12-26. Verify other provider versions separately.
A successful recent pipeline may cover a different branch. Check the commit.
A failed request leaves the panel state unknown. Check credentials and the entity selector before treating an empty result as healthy.
