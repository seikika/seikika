---
id: D01M90WK6MM7DHQVM0M2JER7VBE
decided: 2026-12-04T16:01:08Z
---

# An entity page reads as a report card among its peers

## Decision Outcome

**The `guide` template's first two sections now show an entity against the rest of its kind.**
Readers asked what a number means before they asked what it is. A crate's 49 unwraps say little
until the page shows that 19 of the other 20 crates have fewer. The design was chosen from three
prototypes (K, L, M) built on this repository's report. The reader picked K, the report card.

| Part | What it shows |
|---|---|
| **About** | The kind's description; the kind with "one of N"; the scorecards that rate the entity and the ones it is out of scope for. Their tracks stay with the campaigns under *How does it relate to the rest?*, so a track is linked once |
| **Facts** | One row per featured fact: the value, the spread of that fact across the kind with this entity marked, where it stands in words, and the thresholds the entity's scorecards set on it, each met or not |
| **Report card** | One row per scorecard, grouped as *Checked by tools*, *Judged by agents*, *Meta-standards* and *Comparisons*: level, how the kind spreads across the scorecard's levels, a tick per check and the next step. A row opens to the next step and the rules. The first row with something to fix starts open |
| **Roster** | The kind's members beside the page, weakest first, with a filter. It is open by default; folded, it is a column of level dots, and the choice is remembered. Phones leave it out |

About and Facts sit side by side (`layout: halves` on the `what` section). The header keeps one
level per scorecard and the totals; the reasons moved into the report card.

**The spread is a distribution, not a rank.** Stacked dots are used while each member can be one
dot (up to 30), bars when there are fewer than 6 distinct values, and a smoothed curve otherwise.
A long tail switches to a log scale. The reader ruled out percentile strips and single-line dot
plots, because they hide the shape of the distribution. The words carry the meaning, and the chart
is `aria-hidden`.

**Which way is better** is shown as "↓ lower is better" or "↑ higher is better", and it tints the
peers this entity beats. It comes from one of two places:

- `better: lower | higher` on a display fact, the same vocabulary comparative rules use;
- failing that, the scorecard checks that compare the field with a number
  (`entity.unwraps <= 30`). Inequalities must agree. An equality agrees only at the end of the
  observed range (`== 100` for a percentage), and `== 0` reads as lower-is-better. Anything else
  shows no direction.

## Pros and Cons of the Options

Those same checks are the thresholds drawn on the chart and listed as chips. A scorecard that
skips the entity sets none.

**Alternatives prototyped:**

## More Information

| Direction | Why not |
|---|---|
| L: a ladder of rungs per scorecard as the page's spine | Strong for the next step, weak for learning what the entity is |
| M: a one-screen dashboard of tiles | Dense, but scorecards are not grouped and the facts lose their peers |
| A view switcher (default, mine, reviewer) | Left until per-person views exist |

Amends [entity-pages.md](../design/entity-pages.md) §1 and [kind-display.md](../design/kind-display.md) §1.
