---
title: Cloudflare Workers connector configuration
description: Settings, defaults, permissions and operating limits for the Cloudflare Workers connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. These settings describe the 0.2 source track. [Connector overview](/connectors/cloudflare/) · [Worked example](/connectors/cloudflare/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `targets` | `{}` | Map each declared `<service>@<environment>` to one Worker script name. Slugs use lowercase letters, digits and hyphens. |
| `includeSchedules` | `false` | Set to `true` to read configured UTC Cron Triggers for the target Workers. The service catalog package already declares the `worker-schedules` record kind. |
| `accountId` | Required with targets | The 32-hex-digit Workers account ID. |
| `token` | Required to read any Worker | Grant the bearer token Workers Metadata Read-Only access for the selected Workers. Keep it in a secret reference. |
| `apiUrl` | `https://api.cloudflare.com/client/v4` | Override the HTTP(S) API base to run against a local emulator. Credentials, query strings and fragments are invalid in this URL. |

## Configure the collector

The service catalog package accepts this object under `with.cloudflare`. For a standalone `builtin:cloudflare` connector, use it as `config`, select `runtime: in-image` and declare `records: [worker-deployments]`. Replace the illustrative account and Worker with your own.

```yaml
accountId: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
token: ${env:CLOUDFLARE_API_TOKEN}
targets:
  seikika-demo@production: seikika
```

A successful deployment read emits `target`, `worker` and `recent`. The read time goes in the message's `observed_at`, which a mapping reads as `observedAt`. Each deployment has an ID, creation time, version IDs and traffic percentages. The service catalog checks the Worker name against the environment declaration. When a request fails, the snapshot does not replace the previous observation. If the card is empty, compare the target key and Worker name with your inventory, then check the account and token. [Workers deployments endpoint](https://developers.cloudflare.com/api/resources/workers/subresources/scripts/subresources/deployments/methods/list/) · [Service catalog package](https://github.com/seikika/seikika/tree/main/packages/service-catalog)

## Audit a scheduled Worker

Set `includeSchedules: true` beside `targets` and use the same Workers Metadata Read-Only token. In a standalone manifest, declare `worker-schedules` in `records` and select it for refresh by external ID. The schedules endpoint returns configuration independently of deployment history.

Open the Service page and find **Cron Triggers (UTC)** under the environment. In the [service catalog fixture](https://github.com/seikika/seikika/tree/main/examples/service-catalog), `*/30 * * * *` means Cloudflare is configured to invoke the Worker every half hour. Compare it with the runbook before editing the trigger in Cloudflare. To verify the job actually ran, inspect invocation history in Cloudflare.

A successful empty list means Cloudflare returned no triggers. An unread Worker has no schedule section. A failed read leaves the last observation to age, so check its timestamp before acting. [Cloudflare schedules endpoint](https://developers.cloudflare.com/api/resources/workers/subresources/scripts/subresources/schedules/methods/get/)

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-cloudflare/src) · [Portal manifest](/operators/manifest/)
