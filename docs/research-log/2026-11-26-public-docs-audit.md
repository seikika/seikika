---
date: 2026-11-26
pr: 126
commit: 80252c295a
---

# Public docs audit

Compared all 31 live content routes against Backstage and six open-source baselines. Built source at `c14c9fb`. Ran the quickstart from a fresh Git repository, including baseline creation, detection of a broken link, and recovery. Verified fixture ownership and field permissions over CLI, HTTP, and MCP. Prepared a Postgres 16 and OpenFGA 1.22.1 source deployment and verified readiness, a token-authenticated identity, and a 401 without a token. The connector scaffold passed 10 conformance checks and emitted the documented sample. The local action suite passed. See the [docs audit](../audits/public-docs-2026-11-26.md) for the scorecard, sources, and remaining work.
