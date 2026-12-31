---
title: Expressions
description: Look up what a CEL expression in a portal can read, which functions it can call, and what happens when it has no answer.
availability:
  requires: [expression-contract]
---

Rules, mappings, computed fields, conditions and filters are written in the [Common Expression Language](https://github.com/google/cel-spec/blob/v0.26.0/doc/langdef.md) (CEL). This page lists what you can rely on from one release to the next. A later release can add functions and variables. It does not change the answer of an expression described here without a note in the release.

```yaml
check: "has(entity.owner) && entity.tier in ['gold', 'silver']"
```

## What each place can read

| Place | Variables | Answer |
| --- | --- | --- |
| `map` of a kind: `id`, `set`, `relations` | `record`, `observedAt`, `connector`, `policy` | Text, a map, and lists of entity IDs |
| `computed` field | `entity`, `inbound`, `policy`, and `paths` when the field has `traverse` | Any JSON value |
| `appliesTo`, `check`, `evidence`, `measure`, `value` | `entity`, `policy`, `cards`, `executionGaps` | True or false for `appliesTo` and `check` |
| `preconditions`, `approval` of an action | `entity`, `inputs`, `policy` | True or false, or the approvers |
| `postcondition` of an action | `entity`, `inputs`, `policy`, `outputs` | True or false |
| `enumFrom` of an input | `entity`, `policy` | A list of text |
| `filter` of an API list | `entity`, `policy`, `scores` | True or false |

`seikika validate` refuses a variable or a function that its place does not have. A computed field cannot read another computed field.

## Handle missing data

Reading a field that is not set gives no answer. Test it with `has()` when its absence means something.

| Expression, on an entity without `owner` | Result |
| --- | --- |
| `entity.owner == 'team:a'` | No answer |
| `entity.owner != null` | No answer |
| `has(entity.owner)` | False |
| `has(entity.owner) && entity.owner == 'team:a'` | False |
| `entity.owner == 'team:a' \|\| entity.archived`, when archived | True |

A check without an answer is **unknown**. An unknown rule does not hold a level back, unless every rule of that level is unknown. To make missing data fail, test it with `has()`. To say that a rule cannot tell, answer `null`:

```yaml
check: "has(entity.audited) ? entity.findings.size() == 0 : null"
```

A rule is also unknown when it cannot work, for example because it compares text with a number. The portal then reports `rule.error` with the rule and one entity, in `seikika test`, `seikika report` and on the operations page. Correct the check when you see it.

## Compare and calculate

- `1 == 1.0` is true, and `entity.count < 1.5` works for whole numbers.
- Values of different types are never equal. `entity.count == '3'` is false for every entity.
- Arithmetic does not mix whole numbers and fractions. A JSON number is whole when it is written without a fraction, so `entity.share * 100` works for `1` and fails for `0.5`. Write `double(entity.share) * 100.0`.
- Text compares by code point, so `'B' < 'a'` is true.
- `size()` and positions count characters: `size('Größe')` is 5.
- `matches()` finds the pattern anywhere in the text. Use `^` and `$` for the whole text. Patterns have no look-around.
- `map` and `filter` keep the order of a list. Over a map, they visit its keys in sorted order.
- `timestamp()` needs a date with a time and a zone, such as `2026-12-31T00:00:00Z`. A duration uses `h`, `m` and `s`, so write a day as `24h`.
- End with a JSON value. Convert a timestamp or a duration with `string()` or `int()`.

`seikika validate` warns with `cel.type` when an expression can never work with the types that the kind declares, such as a check that answers text. The warning does not fail the command.

## Functions

| Group | Functions |
| --- | --- |
| Macros | `has`, `all`, `exists`, `exists_one`, `map`, `filter` |
| Convert | `bool`, `bytes`, `double`, `duration`, `dyn`, `int`, `string`, `timestamp`, `type`, `uint` |
| Test text | `contains`, `endsWith`, `matches`, `startsWith`, `size` |
| Change text | `charAt`, `format`, `indexOf`, `join`, `lastIndexOf`, `lowerAscii`, `replace`, `reverse`, `split`, `substring`, `trim`, `upperAscii` |
| Read dates | `getDate`, `getDayOfMonth`, `getDayOfWeek`, `getDayOfYear`, `getFullYear`, `getHours`, `getMilliseconds`, `getMinutes`, `getMonth`, `getSeconds` |

An API filter does not have the functions that change text, and [limits how much work it does](/users/api/). There is no function for the current time, because a score must depend only on the portal's data.

## What can change

The text of errors and warnings can change in any release, and `seikika validate` can warn about more mistakes. Do not match on that text. Expressions in a manifest have no time limit today, and a later release can add one. The codes, such as `rule.error` and `cel.type`, stay.
