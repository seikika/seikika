---
id: D01M8WNGJWM5WFG1NWHH5SW32XS
decided: 2026-12-03T10:10:00Z
---

# Property filters compare, not only match

## Decision Outcome

A catalog property filter is now a path of property, operator, then value. The operators offered
depend on the field's type, inferred from the values in view:

| Field type | Operators |
|---|---|
| text | is, is not, contains |
| number | is, is not, greater than, less than |
| date (ISO 8601) | is, is not, before, after |
| boolean | is, is not |

*Is* and *is not* pick from the values present. *Contains*, *greater than*, *less than*, *before*
and *after* ask for an operand in a small form, which checks it (a number, or a date as
YYYY-MM-DD) before adding the filter. A chip reads as a sentence ("Open issues > 3"). One filter
per property, combined with AND. Saved filters without an operator mean *is*. Entities without a
value fail a comparison. The CEL filter remains for anything else.

Extends [the cascade select decision](./D01M8TTFW0T8VQJPAX7NJAGEJG2.md), which allowed one value
per property. See [relational exploration](../design/relational-exploration.md).
