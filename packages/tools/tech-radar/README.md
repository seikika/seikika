# A tech radar from Backstage’s file

Reads the JSON file that Backstage’s Tech Radar plugin reads, and shows it as a page of the portal. Each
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
