---
id: D01MB4Z3PDXJHTX1J49B7BX412C
decided: 2026-12-31T02:32:00Z
---

# Promise a written part of CEL, and record every answer that could change

## Context and Problem Statement

This is maintainer work about the box: the expressions in a manifest. It was decided in a coding
session and awaits the owner's review.

Portals hold expressions that we cannot see or migrate. No page said what they may rely on. The
design asked for a type checker and for cel-spec's conformance cases, and neither existed. `validate`
accepted whatever the `cel` crate knew, so a crate update could change customers' scores unnoticed.
Tests found two faults: a list made from a map came out in another order at each evaluation, and a
check that can never work looked like missing data, so its level was still granted.

## Considered Options

- Adopt a strict type checker, as cel-go has. It refuses 24 of our own shipped expressions, which
  answer `null` for "cannot tell", and it knows nothing of a connector's records.
- Run upstream's conformance suite. It tests the crate with extensions we do not offer, not the
  language a portal gets.
- Record what Seikika itself answers, and report mistakes that hold for all values.

## Decision Outcome

We chose the third. [The CEL contract](../design/cel-contract.md) lists what is promised, hidden and
open. In the code:

- The functions are a written list. The engine is pinned to one exact version.
- Seikika's answers to all cel-spec v0.26.0 cases are a ledger under test.
- `map` and `filter` visit the keys of a map in order.
- A rule that fails for another reason than missing data gives the diagnostic `rule.error`.
- `seikika validate` warns with `cel.type` about what can never work with the declared types.

This answers Q10. It adds `lowerAscii` and `upperAscii` to the functions that
[D01MATS2MY6RMZR32PYWJZN1V5K](D01MATS2MY6RMZR32PYWJZN1V5K.md) lists: they were always there.

## Consequences

No outcome, level or field changes, except the order of lists made from maps, which was random. A
portal's own test that expects no diagnostics can fail when it has a broken rule. A call of
`value()`, `or()`, `orValue()` or `hasValue()` is now refused by `validate`. It could never answer.
The repository gains 460 KB of test cases under the Apache License 2.0.

## Confirmation

`cargo test -p seikika-expr -p seikika-model -p seikika-derive` fails when an answer changes. Reopen
when an engine update changes the ledger, or when a portal reports a false `cel.type` warning. The
proposals that would break portals are §7 of the design and are not part of this decision.
