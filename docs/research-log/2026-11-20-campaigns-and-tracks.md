---
date: 2026-11-20
pr: 10
commit: fc726e2d05
---

# Campaigns and tracks

**Context:** D01M7Y11G0YZT23W26Z9D3XW68Y

Compared Spotify Soundcheck (tracks vs campaigns, milestones, target %), Cortex Initiatives (level or rule goals on a scorecard), OpsLevel Campaigns (DRAFT→ENDED; separate from continuous rubric), and Port Initiatives (dashboard mode). Design: manifest `tracks` + `campaigns` with `includes` (`atLeast` / `rules`); progress = meeting/inScope over intersection of non-skipped entities; surfaces on derive, report, CLI `campaign`, API `/v1/campaigns`, MCP `campaign_report`, minimal UI `/cgn`. S4S ships `portal/campaigns.yaml` (`skill-silver`, `cli-skill-coverage`). Vendor marketing hosts partially blocked; GitHub/docs mirrors used
