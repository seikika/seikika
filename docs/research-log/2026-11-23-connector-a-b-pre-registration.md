---
date: 2026-11-23
pr: 52
commit: 5090344e41
---

# Connector A/B pre-registration

**Context:** `experiments/connector-ab`, D01M833YAH8MT4VY2W4K1PYAEHB

Designed before any arm ran. Question: cloud/SaaS connector authoring across the package-author lifecycle in Seikika vs Port Ocean vs Backstage. SaaS under test is Forge, a local Jira Cloud-shaped mock (Bearer auth, paginated projects/issues, then components), with two tenants. Open-source pins: `port-labs/ocean@f9f3948e`, `backstage/backstage@feeadd4d`. Hypotheses C1–C3 and the bar are in the README. Catalog: `portal/benchmarks/connector-ab.yaml` (status designed). Forge smoke-tested: project list, search and components endpoints return fixture data under the tenant tokens
