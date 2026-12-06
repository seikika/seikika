---
date: 2026-12-03
pr: 336
commit: d7d5e41eb5
---

# Federation misconfiguration hunt

A hunt for configurations that should fail wrote 146 single-fault cases (55 manifest, 91
organization) against valid baselines and printed what the engine said before writing any
expectation. Several passed with no diagnostic at all and now report one
(D01M8WMM84JYSMHZQ63SSXBKJ2D): disagreeing `shared`/`distinct` declarations, two stewards,
ambiguous, conflicting and shadowing aliases, `terms` that apply to nothing, a namespace named
`id`, extension `sources` for fields it doesn't declare or doesn't read, reads of undeclared fields
(`ci.covrage`), unknown `set` keys, extension rules matching no entity, a portal fragment that isn't
a map, catalog aliases pointing at nothing, scopes and fixtures naming an undeclared connector, and
an unused package. The new field-read check added no error to the repo's own portals, the
reference portal or the 16 scenarios; `map.no-match` fired in two scenarios, where a portal's scope
excludes an extension's only records, and they now assert it. A coverage guard fails when any
emitted code has no case (deleting one case made it name `term.conflict`), and 21 cases replayed
through `seikika validate --tree` fail the same way with the same vocabulary findings. Limits: the
cases are written by the author of the checks, so they show what is caught and not what was never
thought of, and derive checks one record per rule, so a key that varies by record can be missed.
