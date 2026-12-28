---
id: D01M8Y7GGW77FDT9PYVJ3GN129S
decided: 2026-12-03T22:00:00Z
---

# The core decides which kinds hold the portal's own model, and the rail names each part once

## Context and Problem Statement

This refines [the rail lists kinds](./D01M8XGKQQY4MWEVQRZFPW3BR0E.md) and the meta side of
[one collection view per list](./D01M8X97VNP9RWQ2N9CD8XBG9RP.md).

**Problem.** Four places decided independently which kinds are "meta", and they disagreed.

| Where | How it decided | What it said about a scorecard on `Campaign` |
|---|---|---|
| `meta.rs` (`describe portal`) | Records from the connector that sends `scorecard` records, plus `assessment` | Meta-standard |
| `@seikika/ui` `META_SUBJECT_KINDS` | Seven kind names | Standard |
| `@seikika/ui` `META_KINDS` | The seven names plus `Track` and `Campaign` | The kind is meta |
| Report `KIND_LISTS` | Four kind names with their own list page | The kind's list is the campaigns page |

So `meta-campaign`, `health-campaign` and `meta-track` showed as standards although they rate the
portal's model. The meta rail then listed the same thing twice. Under its Catalog item it listed
Campaign, Track, Rubric, Assessment and Scorecard as kinds. Those same five also had their own
rail items. Each kinds-list link opened the same page as its rail item, or a second list with a
different count.

## Decision Outcome

**Decision.**

- **One definition, in the core.** `seikika_derive::model_kinds` says which kinds hold part of the
  portal's own model and which part: `scorecard`, `rule`, `kind`, `field`, `connector`, `rubric`,
  `track`, `campaign` or `assessment`. It reads the records that feed each kind, never its name.
  `assessment` records count from any connector. The describer's record names count only from the
  connector that also sends `scorecard` records. `describe portal`, judged-rule detection and the
  report all use it.
- **Reports carry it.** Every kind has `kinds[kind].model`: the part it holds, or `null` for the
  work's kinds. Each scorecard that is not a comparison has `role`: `meta` when its kind holds a
  part of the model, `standard` otherwise. `@seikika/ui` reads both (`modelPart`, `kindRole`,
  `scorecardRole`). The kind-name lists stay only as a fallback for older snapshots, which lack the
  key, and for the scorecard, track and campaign entities a report adds itself. Those entities go
  into the kind that holds the same part, whatever the portal named it.
- **Each part of the model appears in the rail once.** Tracks, campaigns, scorecards, rubrics and
  assessments have their own rail item on each side. The rail's kinds list leaves out the kinds
  that hold those parts. The meta-catalog's list keeps the parts with no item of their own: rules,
  kinds, fields and declared connectors. The catalog pages still list every kind. A kind with its
  own list page links there.

**Also.** A federated report's kind pages use the same cards and grid as any other. Each entity
names its source in a Source column that can be grouped and filtered, and on its card when the
kind spans several sources. The source picker stays in the address (`?source=`), and an older
`?group=repository` link opens the grid grouped by source. The separate federated list is gone.

## More Information

See [report-ux §7](../design/report-ux.md#7-standards-and-meta-standards) and
[kind display §5](../design/kind-display.md#5-the-rail-and-the-assessment-page).
