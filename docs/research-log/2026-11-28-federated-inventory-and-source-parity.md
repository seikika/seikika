---
date: 2026-11-28
pr: 171
commit: 07bc57f8dd
---

# Federated inventory and source parity

- Reviewed primary documentation for Google Cloud Asset Inventory, Wiz Security Graph, Backstage, AWS Config, Azure Resource Graph, GitHub repository identity, and W3C PROV. Recorded the source model, tradeoffs, and gap assessment in [Federated inventory and report publications](../design/federation-inventory.md).
- An independent verifier generated the real Seikika for Seikika report and reconciled it with the seeded organization example. The captured source had 7 tracks, 2,612 catalog items, 9 campaigns, 45 level scorecards, 744 assessments, 6 rubrics, and 9 comparison factors. It checked each imported ID and its source, relationship endpoints, evidence, and score rows. The canonical repository retained the parent and child scores and fields.
- The verifier repeated the checks through the offline report and the loopback guest view. Chromium covered 390 px and 1280 px without page errors or horizontal overflow. Local replay from the prepared snapshot took 1.3–2.1 seconds. Rebuilding the source snapshot with pinned checks took about 33 seconds. The loop used fixtures for organization inventory. [Replay command](../../examples/github-org-federation/README.md#replay-federation-locally)
- The regenerated source included three additional indexed documents from this change, for 2,615 catalog items. The parity check matched all of them and preserved the other section counts. [Design audit](../audits/federated-inventory-2026-11-28.md)
