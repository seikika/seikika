---
id: D01M8ZPNRGWN5AA8JPPFZ3Z3PHF
decided: 2026-12-04T04:58:19Z
---

# The report home leads with the inventory, provisionally

## Decision Outcome

**The Overview now opens with the work's kinds, before the status.** Readers new to a portal, or to
the repositories it covers, first want the breadth: what kinds of thing exist, and what a few of
them are. The standards are about those things, so they attach to the kinds. The fleet-health
verdict, tracks, campaigns and scorecards that needed the first screen under
D01M7XY1QYKW2D0HMSG50R0XTQH follow below the inventory, unchanged.

The inventory is the catalog's kind cards, which the Catalog page uses too:

- Cards sit in their `kindGroups` and pack into columns by height. A one-member kind takes a few
  lines; a large one takes more, so the whole inventory reads in a scroll.
- Each card names the kind, its member count and the first sentence of its description.
- It lists its first members, each with a dot for its weakest level: every member of a kind of up
  to 10, else 6, 8 or 10 as the kind grows.
- It shows the existing level bar, then each scorecard that rates the kind with the share of
  entities at that scorecard's top level.
- The kind search also matches member names. A card that matched only by members lists up to 12
  of them and counts "N of M".
- Every link in a card is at least 24 px square (WCAG 2.2 target size).

**This is provisional.** It is an improvement on the status-first home, not a settled design. It
adds no model concept:

- no cross-kind facet for what a standard is about (security, testing, docs);
- no declared nesting of one kind under another (fields under kinds, assessments under rubrics).

## Confirmation

Both were prototyped and are left for when readers have used the inventory. The long-term
direction is likely personal: a home assembled from many cards and views.

## Pros and Cons of the Options

**Alternatives prototyped on this repository's and the acquisition scenario's reports:**

| Direction | Why not now |
|---|---|
| Ranked levers (fixes by entities lifted) as the home | Useful as a widget, but readers new to a portal need the breadth first |
| A one-sentence briefing with a standards map and campaign timeline | Reports status, not what exists; the map and timeline may return as their own views |
| A table of portals with a header scope picker | Only for federations; the header scope picker is likely later |
| Kinds × concerns matrix | Too sparse for the information it carries |
| A directory of every member name in columns | Dense, but names alone say too little; its column flow is what the cards adopted |

## More Information

Amends [report-ux.md](../design/report-ux.md) §1 and §6.
