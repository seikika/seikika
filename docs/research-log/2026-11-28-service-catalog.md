---
date: 2026-11-28
pr: 172
commit: a20f74c204
---

# Service catalog

- Compared the identity, ownership, deployment, and linking contracts in Backstage, Port, OpsLevel, and Cortex with the observability playbook. Checked the documented Cloudflare and Grafana response shapes against the demo's actual endpoints. [Design, trade-offs, and primary sources](../design/service-catalog.md)
- Ran the service catalog kit against Grafana LGTM 0.41.2 in Docker and the loopback Cloudflare and GitHub emulators. Both connectors passed all ten stdio conformance checks. The signed-out page matched the active 80/20 version split, a GitHub repository, and isolated Prometheus values for the configured service. It distinguished zero from missing data, and a failed Cloudflare read produced no replacement snapshot. Chromium exercised search, the entity deep link, and dashboard and runbook links.
