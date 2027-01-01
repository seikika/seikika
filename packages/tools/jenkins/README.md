# Jenkins on a component’s page

Use this panel to see the latest builds of a component’s job, or the last build of each branch or job when it names a multibranch project or folder. The package contains only settings. You can add the panel without writing a connector.

[Set up tool panels](https://seikika.com/next/operators/tool-panels/)

It needs Seikika 0.24 or later. An older one stops the connector with ``unknown field `probe` ``: use the package at
the release of your Seikika.

1. Store `jenkins-user`, a user who can read the job, and `jenkins-token`, an API token of that user, in your [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/jenkins@REVISION
    with:
      url: https://jenkins.example.com
```

3. Annotate a component with `jenkins.io/job-full-name`: one job, folder or multibranch project, with the folders above it.
   Several have commas between them.

```yaml
metadata:
  annotations:
    jenkins.io/job-full-name: shop/payments
```

4. Run `seikika install` and `seikika validate`, restart the portal and open the component.
   The panel lists the job’s latest builds.

The manifest describes [every setting](seikika-package.yaml). [`tests/`](tests/seikika.yaml) is the smallest
portal that can include the package: check it with `seikika test packages/tools/jenkins/tests`.
[`examples/tool-panels`](../../../examples/tool-panels/README.md) runs it against a stand-in of the tool.
