---
date: 2026-12-31
---

# CEL conformance and observable behavior

We asked what an expression in a portal can rely on, for [the CEL contract](../design/cel-contract.md).
Engine: cel 0.16.1, on c061b08c.

**The official cases.** We ran all 2,771 cases of cel-spec v0.26.0 through Seikika's own check and
evaluation.

| Result | Cases |
|---|---|
| Agrees | 1,415 |
| Outside: protobuf 688, type checker 34, test-only macros 25, container 13, a variable JSON cannot hold 2 | 762 |
| Refused before it runs, because Seikika does not offer the function or syntax | 574 |
| Differs: `type(x)` as an answer is its name in text (15), `reverse` works on text only (5) | 20 |

**cel-go as a second opinion.** We recorded 11,092 evaluations while the portals in this repository ran
their tests, and repeated them with cel-go 0.33.5.

| Result | Evaluations |
|---|---|
| Same answer | 9,292 |
| Both fail | 123 |
| Different: the order of a map's keys | 1 |
| Not repeated: they call functions of Seikika's own test format, such as `score()` | 1,676 |

cel-go's type checker refused 24 of the expressions, all of the form `cond ? check : null`. Run without
the checker, they gave the same answers.

Of the 135 promised cases, 86 gave the same answer and 42 failed in both. In up to three of the 86, the
order of a map's keys differed: cel-go chooses one at each run. The other seven:

- `has(entity.s.x)`, where `s` is text, is false in cel-go. cel-spec calls it an error, and so does Seikika.
- A map with one key twice is an error in Seikika. cel-go keeps one.
- Four answers have no JSON form, such as a duration or `1.0 / 0.0`, and fail in Seikika at the end.
- `type(entity.n)` answers its name in text in Seikika.

**Published releases.** We gave the 135 promised cases to `seikika-expr` from crates.io. 0.21.0 gave the same
answer to 133. The other two depend on the order of a map's keys, which was random. 0.20.0 gave 118,
because it does not have the string functions that 15 cases use.

**Faults found, and fixed with this work.**

- `entity.labels.map(k, k)` gave another order at each evaluation.
- A check with a typo or a wrong type looked like missing data. Its level was still granted, and nothing
  told the operator.
- `validate` accepted each function that the engine happened to know, such as `orValue()`, which could
  never answer.

**False alarms.** `seikika validate` with the new `cel.type` warning found nothing in 144 portal
directories of this repository, and all four deliberate mistakes in a bad one.

The new `rule.error` found one real mistake: a fixture of our own portal gave a number where its rule
reads a list, and nobody had noticed that the rule was unknown. At first it also reported
`a || (known ? b : null)` in a shipped package. That is a deliberate "cannot tell", so calculating with
`null` now counts as missing data.

**Permission.** cel-spec, cel-go and cel-expr are under the Apache License 2.0, which permits copying the
cases with the license beside them. cel-go is run by hand and not distributed. Recheck when we take a
later version.

**Limits.** The recorded expressions are those of this repository. The comparison with cel-go is not
repeated in CI.
