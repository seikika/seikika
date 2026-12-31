---
id: D01MB4VTP9F851CJ3RQXX41Y1Y6
decided: 2026-12-31T01:36:00Z
---

# Share decision invariants and link directly to suite cases

## Context and Problem Statement

Maintainers need to trace a breach to the decision it violates and the evidence
that would catch it. The same OCI tag check appeared under two decisions.
Moving a test suite also meant editing each guard that named its file.

## Considered Options

- Keep one guard per decision and check. This repeats ownership and paths.
- Merge by file. One file can contain checks with unrelated failure modes.
- Share an invariant when its obligations coincide and let a named suite own
  a case when that case already tests the decision.

## Decision Outcome

Use the third option. This changes the one-decision shape in
[D01M92BWVB63N28XT73VD7BR2V0](D01M92BWVB63N28XT73VD7BR2V0.md) and extends
[dispositions](D01M9R6J82V1DHWVGAJTQFCND7H.md). A measured invariant can
require several independent selectors and protect several decisions. Bind
each selector to its own file. Every selector must resolve. Keep human
criteria separate. A direct suite link names the case and affected decision.
An adopted clause can own the obligation only within its actual scope.

## Consequences

The index shows each decision's evidence and older identifiers. A shared
check can break several decisions at once. Count invariants, suite links
and historical dispositions separately. A smaller count alone says nothing
about the strength of a test.

## Confirmation

Reopen when a shared check no longer protects every linked decision or a
case moves out of CI. The [connector tests](../../crates/seikika-facts/src/declared.rs)
exercise separate selectors and missing paths. The [portal cases](../../.seikika/tests/standards.test.yaml)
check the reverse links.
