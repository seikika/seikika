---
id: D01M99N8QYMHMHDV1N7H97AV9EZ
decided: 2026-12-08T03:00:00Z
---

# An included package's own tests credit the definitions it ships

## Decision Outcome

**When a portal is described, each package it includes that has a test portal
(`<package>/tests/seikika.yaml`) is loaded and its tests are run. Their pins and fixture outcomes
count for every rule, scorecard, kind and field of the including portal whose content matches what
that test portal tested: a kind or field by its hash, a scorecard by its scope (kind and
`appliesTo`), levels and rules' hashes, and a rule by its hash on a card of the same scope. `seikika vendor` keeps `tests/`. The meta-scoring package's tests move into the
package.**

## Decision Drivers

1. **Problem.** An operator who included `meta-scoring` saw every one of its 17 cards, and every
   rule, at `none` on its own meta-standards: `tested`, `decided-on-fixtures` and the fixture ladder
   read only the including portal's `tests:` and fixtures, and the package's real tests lived in
   Seikika for Seikika's `.seikika/tests`. No adopter could earn them, and the package looked
   untested to everyone but its maintainers.
2. **Evidence travels with the package, keyed by content.** [Packages](../design/packages.md) §3.2
   already puts a package's expectations in its own test portal. Crediting by hash means a
   parameter that changes a rule (`titleChars`, say) makes it untested until the operator tests it,
   and an operator's own definitions never borrow credit. Owner and track are parameters that
   don't change what a card rates, so a scorecard matches on its scope, levels and rules, not its
   whole hash. A parameter in `appliesTo`, such as `reviewScope`, rates other entities, so the
   card and its rules keep their credit only at the value the test portal used.
3. **Not excluded from scoring.** Leaving package definitions out of the meta-standards would hide
   a package that ships untested rules, and the meta cards score themselves (D71).
4. **What stays the operator's.** `meta-rubric/in-use` asks for a real assessment in the portal;
   the package's fixture assessments don't count. `meta-scorecard/in-track` needs the operator's
   track (`with: {track: …}`), as [meta-standards.md](../design/meta-standards.md) §4.3 describes.
   A computed field or `appliesTo` whose expression is a parameter (`reviewScope`) keeps its
   credit only at the value the test portal used. The package's test portal therefore runs at
   the defaults an adopter gets; narrowing a card with `appliesTo` is core behaviour, tested in
   the core.
5. **Cost.** One extra portal load and test run per included package each time a portal is
   described; the meta-scoring test portal loads and runs in well under a second.

## Confirmation

Guarded by `.seikika/guards/package-evidence.yaml`.
