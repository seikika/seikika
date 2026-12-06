---
date: 2026-11-20
commit: 3db21fed36
---

# Seikika for Seikika

**Context:** `portal/`, `scripts/self-portal.sh`, D65

`report --static` 1.2 s; full `report` (cargo test + clippy for 15 crates) 1 min 59 s; live `serve` with both connectors, MCP `query` over the stdio bridge, and `refresh crate:seikika-store` in 7.2 s (only that crate's test and clippy jobs rerun). `seikika test portal`: 16/16 expectations over curated fixtures. Workspace metrics cross-checked against `grep` for test counts per crate (all 14 match). First-run results in [design/seikika-for-seikika.md](../design/seikika-for-seikika.md) §5. Rule false positives found and fixed: numbered `## 5. Sources` headings; quoted "SDLC". A time-estimate rule was dropped (market facts look like estimates). Authoring-agent loop on `maintainer-docs`: 5 failing docs fixed; after rebuilding the connector (child process killed, supervisor restarted it) and `refresh`, 4 rose to silver and 1 failed on a forward link to the not-yet-written design doc
