---
date: 2026-11-30
pr: 224
commit: e6f54cd9c0
---

# Connector use cases

Compared how Backstage and Port distinguish catalog decisions, checked the independent identity and dashboard operations in Okta and Grafana, and evaluated Cloudflare’s deployment and Cron Trigger APIs. The directory now lists 19 uses across eight connectors. The capability audit links the reader's decision to the consuming manifest, fixture or implementation. [Market evidence and audit](../audits/connector-product-marketing.md#breadth-of-use)

Ran the Cloudflare connector conformance kit against the local Workers API emulator. Replayed the deployment-only configuration, both record kinds together, a configured half-hourly trigger, an observed empty list, disabled collection without a token and a failed schedule request. All four service-catalog package assertions passed, including the mismatched Worker identity and a missing Grafana dashboard with valid metric data. The public-site browser test followed each connector from its use cases to the labeled example. These observations use local fixtures. [Acceptance kit](../../scripts/service-catalog-acceptance.sh) · [Browser checks](../../npm/report-ui/scripts/connector-guides.mjs)
