---
id: D01M8WMM84JYSMHZQ63SSXBKJ2D
decided: 2026-12-03T00:40:00Z
---

# Federation misconfigurations are reported, not resolved quietly

## Decision Outcome

A hunt for configurations that should fail found a family that passed silently in
D01M8W1HS7H5R80QYAAWY2MXASE's first implementation. Each now reports a coded diagnostic.

**Disagreeing declarations.** Two portals below a parent that declare one word differently
(`shared` here, `distinct` there) are `term.conflict`, an error: nothing says which holds. Two
stewards for one word are `term.steward-conflict`, and two aliases of one source's kind are
`term.alias-conflict`, both errors. The parent's own declaration still wins over a descendant's,
which is how it resolves a team's decision, but it is a `term.overrides` warning so the override is
visible. Alias mistakes are errors: a kind aliased to two words (`term.alias-ambiguous`), an alias
that merges two kinds of one source (`term.alias-shadow`), and an alias under a `distinct` word
(`term.alias-distinct`). `terms.ignored` warns when `terms` or `strictTerms` act on nothing: a
portal with neither children nor a parent, or `strictTerms` on a portal that composes nothing
(a child's `terms` still travel up).

**Extensions.** A namespace may not be `id` (`extension.reserved`), an extension's `sources` may
name only fields it declares (`extension.sources-field`) and sources its own map rules read, or
`native` (`extension.source`).

**Reads of undeclared fields.** A scorecard rule, `appliesTo` or computed field that reads an
`entity.<field>` its kind doesn't declare, or `entity.<namespace>.<field>` its extension doesn't
declare, is `cel.field`. At evaluation such a read is `no such key`, or silently false under
`has()`, so a typo (`ci.covrage`) never reported itself.

**Derivation.** A `set` key the kind doesn't declare is dropped at the merge, so one record per
rule is checked and `map.unknown-field` reported. An extension rule none of whose ids matched an
entity is `map.no-match`. Derive takes one record per rule, so the scale gate's serial path is
unchanged.

**Scenarios.** The organization harness reports coded issues instead of free text: duplicate or
cyclic teams, unknown owners, parents and includes, malformed or unread records, scopes and
fixtures that name a connector the portal doesn't declare, unusable squads, catalog aliases that
point at nothing (`alias.source`, `alias.from`, `alias.to`, `alias.kind`), and entities two
portals give different values (`entity.conflict`). Unknown keys anywhere in a scenario are parse
errors that name the key. Errors stop evaluation; warnings (`team.type`, `interaction.mode`,
`package.version`, `package.unused`, `world.unread`, `term.steward-unknown`) don't.

**An internal corpus pins all of it.** Single-fault cases against a valid baseline, kept beside
the model and harness tests, each with its exact diagnostics, and a guard requires a failing case
for every code the engine can emit. The corpus is not published: the site, the example
write-ups and the docs never name where it is. Twenty-one of its cases are also replayed through
`seikika validate --tree` and must fail the same way.

## Pros and Cons of the Options

Alternatives were keeping the nearest-wins merge silently (a leader can't see a team's decision
was overruled) and making every disagreement an error (a parent could never resolve one).

## More Information

See [enterprise federation](../design/enterprise-federation.md).
