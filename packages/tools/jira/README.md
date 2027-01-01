# Jira on a component’s page

Use this panel to see a project’s open issues, the most recently changed first. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `jira-user`, an account’s email address, and `jira-token`, an API token of that account, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/jira@REVISION
    with:
      url: https://example.atlassian.net
```

3. Annotate a component with `jira/project-key`: the project’s key.
   `jira/component` and `jira/label` narrow it, and `jira/all-issues-jql` adds a panel for a query.

```yaml
metadata:
  annotations:
    jira/project-key: PAY
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel lists its open issues. Jira Data Center also needs `search: /rest/api/2/search` and `auth: {bearer: "${secret:jira-token}"}`.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/jira/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `select` and open issues in a Jira project.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika validate packages/tools/jira/tests` to check the include.
Run `scripts/tool-panels-acceptance.sh` for behavior. The include alone has no assertions.
This check covers Jira REST v3 fixtures. Verify other provider versions separately.
The most recently changed issues cannot establish the size of the backlog.
A failed request leaves the panel state unknown. Check credentials and the entity selector before treating an empty result as healthy.
