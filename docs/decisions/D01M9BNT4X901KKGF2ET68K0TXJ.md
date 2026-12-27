---
id: D01M9BNT4X901KKGF2ET68K0TXJ
decided: 2026-12-08T20:34:07Z
---

# The report card answers first and says the next step once

## Decision Outcome

**An entity's standings now open with a one-sentence verdict, and its rows start folded.** On
Seikika's own crate page it took about 2,100 pixels to learn three things: the agent review holds
bronze, the Rust crates level can't be confirmed because two checks didn't run, and two long
functions stand between it and gold. The totals were said three times, the next step three times,
and every failure opened in full. The design was chosen from four prototypes on that page: A, a
ladder per scorecard; B, the answer first and one fix list; C, a level-by-scorecard matrix; D,
summary cards with a side sheet. The reader picked B with A's ladder behind each row.

| Part | What it shows |
|---|---|
| **Verdict** | One or two sentences: the level held on each scorecard, then each level not confirmed yet and why. With more than three scorecards it counts them instead of naming each |
| **Report card row** | Grouped as before. The level (hollow and marked *unconfirmed* when it rests on checks that didn't run or a review not done), a mark per check grouped by level, how many of its kind rank higher, and how many checks pass. Every row starts folded |
| **Open row** | The ladder: each level with its checks, the held level marked *here* or *not confirmed*, then each failing rule with its fix and evidence. Passing rules are on the ladder, not listed again |
| **Fix list** (`next-steps`) | One numbered step per scorecard from the core's `views[id].next`: *Confirm* a level by running the checks that didn't run, or *Reach* the next level. Each rule shows its fix; its evidence opens on demand |
| **Header** | One chip per scorecard. On a block-based page the totals line is gone, because each row counts its own checks |

**Four outcome words.** A check *passes*, *fails*, *didn't run*, or is *awaiting review*. A level
that rests on either of the last two is *unconfirmed*, which replaces both "not established" and
"provisional" on the entity page. The rest of the report keeps its words until it is revisited.

**The next step lives in `next-steps` alone.** The standings no longer carry a Next column or a
next-step callout. Both blocks stay separate so templates can order them: `guide` puts the
verdict first and `improve` the fix list.

## Pros and Cons of the Options

**Alternatives prototyped:**

| Direction | Why not |
|---|---|
| A alone: a ladder per scorecard, open | Explains a level well, but tall with many scorecards; it became the open row |
| C: scorecards × levels matrix | Scans nine scorecards well, but abstract until learned |
| D: summary cards, checks in a side sheet | Shortest page, but every detail is a click away |

Amends [D01M90WK6MM7DHQVM0M2JER7VBE](D01M90WK6MM7DHQVM0M2JER7VBE.md) (the report card row and the
header) and [entity-pages.md](../design/entity-pages.md) §1.
