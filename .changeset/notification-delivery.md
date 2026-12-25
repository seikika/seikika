---
"seikika": minor
"@seikika/astro-report": patch
---

The portal can send notifications by email, to a Slack incoming webhook and to any receiver of signed webhooks. Configure them under `notifications` in the manifest; they need Postgres. A message holds the title and a link, and access is checked again before it is sent. Webhooks reach public addresses only, unless `SEIKIKA_NOTIFY_INTERNAL` allows a host and port. People can mute a connector and turn email off in their notification settings.
