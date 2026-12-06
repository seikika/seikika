---
date: 2026-11-29
pr: 228
commit: 6f22682bbb
---

# Scoped search recovery

An internal review of federated search found that a changing snapshot and a repeated pagination cursor were reported as connection failures. These known conditions now give distinct, actionable messages; unexpected request failures retain the connection message. Two simulated scoped-search stories exercise the failures and successful retry across desktop and mobile in light and dark. The first probe exposed an ambiguous test locator; after correcting it, all eight targeted views passed. This is fixture-based interaction evidence, not a real-reader study.
