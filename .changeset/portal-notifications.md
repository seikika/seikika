---
"seikika": minor
"@seikika/astro-report": patch
---

The portal has an inbox. It shows approvals that wait on you, how your action runs ended, and messages from connectors, with read and unread state. People see a notification only while they may view the entity it is about. Set `notify: true` on a connector to let it send. Read the inbox with `seikika notifications`, the `list_notifications` MCP tool or `GET /v1/notifications`.
