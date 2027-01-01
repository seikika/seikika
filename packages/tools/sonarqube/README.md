# SonarQube on a component’s page

Use this panel to see a project’s quality gate and measures from SonarQube Server or SonarQube Cloud. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `sonarqube-token`, a user token that may browse the project, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/sonarqube@REVISION
    with:
      url: https://sonarqube.example.com
```

3. Annotate a component with `sonarqube.org/project-key`: the project’s key.

```yaml
metadata:
  annotations:
    sonarqube.org/project-key: payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel shows its quality gate, coverage, bugs and more measures.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/sonarqube/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `select` and quality gate and analysis measures.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika validate packages/tools/sonarqube/tests` to check the include.
Run `scripts/tool-panels-acceptance.sh` for behavior. The include alone has no assertions.
This check covers SonarQube Community Build 26.12. Verify other provider versions separately.
The latest analysis can predate the change. Compare revisions before relying on the gate.
A failed request leaves the panel state unknown. Check credentials and the entity selector before treating an empty result as healthy.
