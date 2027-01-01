# Service catalog

[Describe a service and its owner](https://seikika.com/packages/service-catalog/).

Keep service descriptions and their environments in Git so the team can review changes together. It supplies the default `Service` and `ServiceEnvironment` kinds and optional Cloudflare and Grafana collectors. [Design and portal research](../../docs/design/service-catalog.md)

Include the package once. In the checkout the running portal uses, add a list of declarations to `catalog/services.yaml` and their environments to `catalog/environments.yaml`. Change `root` if Seikika runs from another directory.

- A service has a stable lowercase `id`, `title`, `description`, team `owner`, `lifecycle` (`experimental`, `production`, or `deprecated`), and source project `code`. Its optional `repository` points to the existing Repository in your catalog. Add links using `{title, url}` with absolute HTTP(S) URLs.
- An environment has a `service` slug, `environment` slug, `title`, and an `id` of `<service>@<environment>`. Add `worker`, `serviceName`, and `dashboardUid` for the collectors you enable. Copy those identities into the matching collector targets under `with`. The Service page shows deployment and metric evidence alongside the declared identities and links.

Set `with.cloudflare.includeSchedules: true` to display the configured UTC Cron Triggers under each matching Worker environment. A successful read with no schedules shows an empty inventory.

Use [the demo inventory](../../examples/cloudflare-containers/seikika-forks/catalog/services.yaml) and [include configuration](../../examples/cloudflare-containers/seikika-forks/seikika.yaml) as working examples. Both provider configs default to no targets. The portal needs `seikika-facts` and the Runner, Cloudflare, and Grafana connector binaries beside `seikika` or on `PATH`. Validate your manifest and use the [local kit](../../examples/service-catalog/README.md) to check a three-provider join.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `grafana` and the dashboards associated with services.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/service-catalog/tests` and inspect the 4 fixture checks.
This check covers service definitions and integration mappings. Verify other provider versions separately.
Without an integration mapping a service can lack a dashboard link even when the dashboard exists.
