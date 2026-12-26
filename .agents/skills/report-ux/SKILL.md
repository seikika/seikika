---
name: report-ux
description: >-
  Designs and reviews the hosted seikika report UI when changing inventory,
  scorecards, rule quality, self-service or evidence sharing in saved reports,
  hosted portals and federations.
---

# Hosted report UX

Start with the reader’s question. Someone exploring unfamiliar software needs
a way to learn its parts and purpose. An owner needs evidence, a safe next step
and a way back. Authors need to know whether their standards work. Give these
jobs the same attention as the executive decision about quality.

## When to use

1. Changing the reader in `npm/report-ui`, a catalog projection or the published report data.
2. Reviewing whether the published page is explorable without the live UI.
3. Comparing Seikika's static report to Cortex, OpsLevel, Port, or OpenSSF Scorecard.

## Procedure

1. State the decision, reader and costly wrong answer before looking at the page.
2. Check the first viewport against that decision. Use the examples below to cover all four jobs for a shared report change.
3. Confirm modes exist and deep-link: Overview, Catalog, Campaigns, Scorecards.
4. Confirm Scorecards opens ranked by `none` debt (not an equal pill wall) and Campaigns by lowest progress.
5. Confirm an expanded entity lists pass, fail, unknown, and skipped outcomes.
6. Confirm failing rules still lead with fix text and evidence; passing rules stay compact.
7. Confirm filters cover level and outcome, empty states offer Clear, and search matches short or full entity id or any rule name.
8. Confirm labels read as words: scorecard titles before code names, one level badge everywhere, rule lists labelled with the outcome they contain, each level's rules shown with what they ask for, and row failures led by the next level's blocker.
9. Reject a layout that is only scorecard pills plus fail-only rows, an Overview that leads with Catalog-by-kind, a row that nests a link inside a clickable row, a 0% shown for a campaign with nothing in scope, or a bar that leaves unscored entities out.
10. Open the page in Seikika's own portal with `scripts/self-portal.sh serve --quick`, then run `mise run acceptance:self-pages`. Real names, sizes and unread sources show what a fixture hides ([how to review a page](../../../docs/design/page-inventory.md#review-a-page-in-our-own-portal)).
11. Judge the change with the `design-audit` skill: a blind auditor scores before and after, and the change is done when no usability score falls.

```
seikika report .seikika --skip runner,github-actions -o web --out npm/site/.generated
```

## Reader jobs

| Reader | First question | Must see without hunting |
|---|---|---|
| New contributor | What lives here and where do I start reading? | A named unit, purpose, source path, connection and the boundary of the inventory |
| Operator | Can I do this here? | Target, preview, authority, confirmation and evidence of completion, or a specific handoff |
| Standard author | What could this rule miss? | Its own assessment, the example that would expose the gap and the separate work results |
| VP of engineering | Are we meeting our own bar? | Fleet summary, worst scorecards, catalog size by kind |
| Platform / standards owner | Where is debt concentrated? | Per-scorecard level bars, filter to `none` / failing |
| Entity owner | What do I fix next, and what already passes? | Entity page across scorecards; every rule outcome |
| Agent | What is the evidence and the fix? | Rule, outcome, fix, evidence list |

### Try the handoffs

- On an unfamiliar project, look up a concept in the guide. Follow a document and a source path into a record. Distinguish a declared connection from a shared name. Count one path once within a publication even when several tools report it.
- Share one finding, then open it against another edition with the same snapshot label. A mismatch must be visible before relying on the evidence. A data ID alone cannot authenticate its source.
- Pair a saved report with a request-capable sandbox. Use a harmless target. A definition describes the action, a preview describes the request, approval permits the change, and only a run with a checked outcome demonstrates success.
- Start from a passing work result. Inspect the rule’s own quality and find a missing test or unresolved review. Try a positive and negative fixture. Report an unrated definition as unknown. Even complete coverage cannot establish that the author chose the right policy.

## Patterns adopted

| Source | Keep | Drop for this page |
|---|---|---|
| OpsLevel Maturity Report | Pass and fail checks together; level progress | Live "Fix this" actions (static report) |
| Cortex Bird's eye / All Scorecards | Fleet overview, drill-down, filter by level and failing rule | Org hierarchy grouping (repo portal has no teams tree) |
| Port | Catalog is the system of record; scorecards overlay it | Initiative dashboards and alerts |
| OpenSSF Scorecard viewer | Every check listed with reason / remediation | 0–10 weighted aggregate as the primary signal |
| Dashboard design patterns | Overview → detail-on-demand; URL state | Multi-page apps; personalization |

## Boundaries

Do not show a standard and a meta-standard with the same mark. A standard says Standard and draws a ladder. A meta-standard says Meta-standard and draws that ladder inside a frame. Gold on a meta-standard means well-formed, not that the work passed.
Do not ship fail-only entity bodies: that erases the standard the team already meets.
Do not omit the catalog: a score without "what exists" is trivia.
Do not put thirty equal-weight pills in the first viewport; overview owns that space.
Limitation: this page is a snapshot with no facets; it is for repo portals, not a central portal's private data.
On error (missing `catalog` or `scores` in the JSON), show a clear load error and do not invent empty charts.
