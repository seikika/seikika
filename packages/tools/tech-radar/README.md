# A tech radar from Backstage’s file

Use your existing Backstage Tech Radar JSON file to publish the radar in your portal. Each
entry becomes a `Technology` in the catalog, so a scorecard can check the radar itself. It holds settings
and no code or standards. [Show a tech radar](https://seikika.com/next/operators/tool-panels/#show-a-tech-radar)

1. If the file needs a sign-in, store the credential in your
   [secret store](https://seikika.com/operators/secrets/). This example uses `github-token`.
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/tech-radar@REVISION
    with:
      url: https://api.github.com/repos/acme/radar/contents/radar.json
      auth: {bearer: "${secret:github-token}"}
      owner: group:default/platform
```

3. Run `seikika install` and `seikika validate`, then restart the portal. **Tech radar** appears in its menu.

The manifest describes [every setting](seikika-package.yaml). `seikika test packages/tools/tech-radar/tests`
checks which ring, area and reason an entry gets. A scorecard that reads a ring should compare it without case:
each file spells its own rings, and Backstage’s sample writes `HOLD`.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `url` and the technology radar entries.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/tools/tech-radar/tests` and inspect the 4 fixture checks.
This check covers Backstage Tech Radar sample format. Verify other provider versions separately.
An omitted technology has no recorded recommendation. Verify the source file before inferring a policy.
