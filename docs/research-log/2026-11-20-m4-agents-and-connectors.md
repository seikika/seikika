---
date: 2026-11-20
commit: 3bb5c8e1e7
---

# M4: agents and connectors

**Context:** `scripts/m4-acceptance.sh`, Postgres 16 + OpenFGA v1.22.1, Chromium via Playwright

Fed only by real connectors (github and git-files in-image against `tools/mock_github.py` and a local checkout; the IdP via the SCIM connector provisioned by `tools/scim_feed.py`): the five derived outputs are **byte-identical** to the reference model. Conformance kit: github 13/13, git-files 10/10. A1 (`seikika owner` → MCP: verified via CODEOWNERS), A2 (ledger unverified, with the CODEOWNERS evidence and fix), A3 (erin: levels, details locked with who can see them), A4 (bob: failing rule and fix), A5 (CEL filter → ledger, legacy-tool, platform-infra), **A11 in a browser**: Refresh → snapshot 24 → 27 in 872 ms, `branch-protected` pass → fail after the mock GitHub change. SCIM membership removal enforced in 0.56 s. The first A11 run failed because the page unmounted its Refresh control while reloading; fixed by keeping data on screen during reloads
