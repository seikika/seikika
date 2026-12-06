---
date: 2026-11-20
commit: 459a045728
---

# CI runs 13–14 and the conformance kit on the new connectors

Run 13/14: M3 acceptance passes in CI for the first time (the polling fix); `report-action` passes; M4 acceptance then failed at the github conformance kit (5 passed, 6 failed). Cause: the `github` connector advertised `workflow-runs` even when `actions` wasn't configured. Running the kit against the Seikika-for-Seikika connectors, which it had never covered, found more: the runner ignored resync `kinds` (wrong-kind records), and the runner and workspace refreshes over-returned and never reported unknown ids as `not_found`. Fixed (capabilities follow configuration; a `Sink` narrows runner output to what the command asked for; workspace refreshes one action ref and reports unknown prefixes); github 13/13, workspace 14/14, surfaces 13/13, ci-lint 11/11; CI now runs the kit on the three S4S connectors
