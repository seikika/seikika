---
id: D01M9EKW8TNHM234TH7H35BRR3J
decided: 2026-12-10T01:00:00Z
---

# A reserved kind that describes the work declares `role: standard`; Language and Unit do

## Decision Outcome

**A reserved kind is meta unless the core declares it `role: standard`. Language and Unit carry
that declaration, because their entities describe the work: what the code is written in and which
projects own it. Readers list them in the work's catalog with the kinds they describe, and a
scorecard on either is a standard. The other thirteen reserved kinds stay meta.**

This amends [a kind can declare that it holds records about the standards](./D01M99MSSYG6AVHB0KMES4WRTK9.md),
which made every reserved kind meta, and builds on [native language resolution](./D01M9CRSW2S96VQCG91H9CDSGZN.md),
which added Language and Unit.

## Decision Drivers

1. **Problem.** When the core added Language and Unit, the rule "every reserved kind is meta" put
   them in the meta-catalog beside Scorecard, Rule and Kind. A reader looking for what the
   repository is written in found nothing under Code and nothing on the overview; the breadcrumb
   of a language page read "Meta-catalog / Code / Language". A scorecard that rated languages, such
   as one on profile coverage, would have counted as a meta-standard though it rates the work.
2. **Declared, not inferred.** The same reason as the decision it amends: the core's own kind
   definitions say what each kind holds, in the field that already exists. Reading
   `identityFrom: [connector:seikika-languages]` or the kind's group would infer it.
3. **Only the core declares it.** A portal cannot declare a reserved kind, so no portal can move
   the platform's own kinds out of the meta-catalog. `role: standard` on a portal's own kind
   remains the default and changes nothing.
4. **One meaning everywhere.** `meta_kinds`, the report's kind marks (`role: "standard"` beside
   `reserved: true`), the meta-signals rollup, `seikika meta` and the UI's `kindRole` read the same
   set: every reserved kind that does not declare `role: standard`, plus the kinds that declare
   `role: meta`.

## Confirmation

Guarded by `.seikika/guards/reserved-kinds.yaml` (`reserved-work-kinds-are-standard`).
