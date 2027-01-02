---
title: Service catalog
description: Declare software services and connect their code, deployments, and operational metrics.
sidebar:
  label: Overview
  order: 1
---

Start with the details someone needs when they look up a service. Who owns it? Where’s the code? Which dashboard shows what’s happening in production?

The package adds two searchable kinds, `Service` and `ServiceEnvironment`. Give each service a stable slug, title, description, accountable team, lifecycle and source repository. Use `{title, url}` entries for source, runbook, dashboard and on-call links.

[Pin and install a package](/packages/#pin-and-install) · [Manifest and inventory examples](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers/seikika-forks)

## Configure the inventory

Add the package to your portal manifest. Set `root` to the checkout directory that contains `catalog/services.yaml` and `catalog/environments.yaml`. The default uses the working directory.

```yaml
include:
  - package: github:seikika/seikika/packages/service-catalog@v0.23.0
    with: {root: .}
```

Declare each environment under the same service slug. Use the actual Worker name, OpenTelemetry `service.name`, and dashboard UID for that environment. A Service page can show active version traffic splits, recent deployments, and a few metric values with the time of observation. Use the dashboard for time-series investigation. [Cloudflare connector](/connectors/cloudflare/) · [Grafana connector](/connectors/grafana/) · [Observability playbook](/operators/observability/)

Run `seikika validate` on your manifest. To try the joins locally, use the test kit, which runs Grafana in a container and emulates Cloudflare and GitHub. [Package reference](https://github.com/seikika/seikika/tree/main/packages/service-catalog) · [Local test kit](https://github.com/seikika/seikika/tree/main/examples/service-catalog)
