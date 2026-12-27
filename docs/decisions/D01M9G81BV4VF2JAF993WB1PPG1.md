---
id: D01M9G81BV4VF2JAF993WB1PPG1
decided: 2026-12-10T12:00:00Z
---

# A scorecard can declare its role; `meta-language` declares `role: meta`

## Decision Outcome

**A scorecard's `role` field (`meta` or `standard`) says which side it rates, whatever its kind
holds. Without it, the scorecard takes its kind's role, as before. The meta-scoring package's
`meta-language` card rates Language entities but asks whether the portal's profiles assign each
language standards, so it declares `role: meta`.**

This builds on [a kind can declare that it holds records about the standards](./D01M99MSSYG6AVHB0KMES4WRTK9.md)
and [Language and Unit declare `role: standard`](./D01M9EKW8TNHM234TH7H35BRR3J.md).

## Decision Drivers

1. **Problem.** Once Language declared `role: standard`, every scorecard on Language became a
   standard. `meta-language` rates the portal's language profiles, not the code, so it moved from
   the meta-standards into the operator's own standards. Moving it back by kind would put the
   work's other Language scorecards in the meta-catalog.
2. **Declared on the card.** The kind says what its entities are; the card says what it judges
   about them. The two differ only for a few cards, and each says so in the field. Inferring it from
   the card's rules or package would be a guess.
3. **One meaning everywhere.** `seikika_derive::model_kinds::is_meta_card` is the only reader:
   the report's scorecard `role`, `seikika meta`, the meta-signals rollup and the meta-scoring
   role test call it. The UI already reads the report's `role`.
4. **Compatible.** The field is optional and absent from every existing manifest, so no portal's
   scorecards change role unless it declares one.

## Confirmation

Guarded by `.seikika/guards/reserved-kinds.yaml` (`a-cards-own-role-wins`).
