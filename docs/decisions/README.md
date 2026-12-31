# Decisions

Use one Markdown file per decision. The filename is the id, and the filenames sort by the time the decision was made.

An id is `D` plus a ULID (26 Crockford characters). Mint one with `python3 scripts/decision-id.py` and add `docs/decisions/<id>.md`. After the [one-time heading migration](D01MAV4TT4P8YSHQ2VRVW8CTHET.md), keep each merged decision immutable. Record a change as a new file and update the design doc it points at. The one exception is a relative link whose target moved or never resolved: point it at the same content's current path, or make it plain text if the content is gone, and change nothing else ([D01M97554M5GE1XD815V74FAA40](D01M97554M5GE1XD815V74FAA40.md)).

D1–D98 were backfilled. Those files have a `legacy` field, and a citation of the old number still resolves. A backfilled id ends in sixteen zeros: the random part is empty, and the time is the commit that added the row.

Open questions are [questions.md](../questions.md). The format, the comparison, and the backfill are [decision-files.md](../design/decision-files.md).

## Write a record

Follow this [MADR](https://adr.github.io/madr/) outline. Give the decision an action title.
Name the owner and explain the problem, choice, trade-offs, evidence and trigger for review.
Keep a single **Decision Outcome** section. Omit optional sections when they add nothing.
Keep the original date in UTC. Replace all placeholders before committing.

```markdown
---
id: <output of python3 scripts/decision-id.py>
decided: <UTC timestamp>
---

# <Action and scope>

## Context and Problem Statement

<Owner, problem and any earlier decision this changes.>

## Considered Options

<Viable alternatives and why they lost.>

## Decision Outcome

<What we chose and why.>

## Consequences

<Benefits, costs and what changes for users.>

## Confirmation

<How to detect a breach and when to reopen the decision.>
```

For complex choices, add **Decision Drivers**, **Pros and Cons of the Options** or
**More Information**. Link a named suite case, adopted standard, successor or source in
[dispositions](../../.seikika/dispositions/), or a specific breach in
[guards](../../.seikika/guards/). A change can replace only part of a decision.
State which part and cite its predecessor.

## Browse and check

From the checkout root, run `python3 scripts/decision-id.py --index` with PyYAML installed.
It prints Markdown with links relative to the checkout root. Search by title, id or section.
The index joins guards and dispositions, including each named suite case.
Shared guards list all required checks under each applicable decision.
See [evidence formats](../design/assessment-trust.md) for examples. A measured entry names a
check, a judged entry names a review criterion and an unguarded entry records a gap.
A decision can have both a check and an open gap. Read each statement separately.
Follow the [historical review](../design/assessment-trust.md#historical-review) for the limits.
A missing section means the author did not label it separately. The original prose can still
explain the trade-off. Two records lack a frontmatter date and appear as unknown.

With PyYAML installed, run `python3 scripts/decision-id.py --self-test` from the
checkout root. It checks the ULID vector and requires one nonempty outcome in
each record. Put the choice in prose outside code fences and HTML comments.
A placeholder such as `TBD` or the unfilled outcome prompt fails. The check also
reconciles the historical inventory with its evidence. Reviewers still judge
the reasoning and whether a named check detects the breach.
