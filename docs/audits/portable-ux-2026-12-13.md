# Can maintainers tell a failed requirement from missing evidence?

**Yes in this trial.** All three new reviewers distinguished a suite that fell one pass short from a subject with no measurement. All three earlier reviewers had to guess the next actions. The new report passed the [design panel standard](../../standards/design-panel.yaml). Ten of fourteen median scores rose and four held steady. The remaining weak spot is how interactions feel, which still scores 2 out of 4.

In the archived trial, **one of three** subjects in scope meets the rule. Click passes. The itoa selection passes eleven tests with zero failures and falls short of twelve. Pending has no signed measurement. Guide has an approved exemption. A missing receipt leaves the run unverified. It says nothing about whether someone actually ran the tests.

| View | Earlier | Revised |
| --- | --- | --- |
| Decisions on desktop | [Catalog](evidence/portable-ux-2026-12-13/before-catalog.png) | [Catalog](evidence/portable-ux-2026-12-13/after-catalog.png) |
| Pending on mobile | [Detail](evidence/portable-ux-2026-12-13/before-pending.png) | [Detail](evidence/portable-ux-2026-12-13/after-pending.png) |

## What readers could answer

Three independent agent reviewers per version received the same [five tasks](evidence/portable-ux-2026-12-13/tasks.txt) and [rubric](evidence/portable-ux-2026-12-13/rubric.md). Each reviewer saw one version, without its history or scores. G–I read the earlier report and J–L read the revision. The [full record](evidence/portable-ux-2026-12-13/panel.json) preserves each answer, steps, obstacle, score citation and finding.

| Task | G | H | I | J | K | L |
| --- | --- | --- | --- | --- | --- | --- |
| T1 Count the subjects in scope and name the rule | success | success | partial | success | success | success |
| T2 Decide what itoa and pending need next | partial | partial | partial | success | success | success |
| T3 Identify the edition and decide if pending ran | success | success | success | success | success | success |
| T4 Read both Rust awards, ceilings and counts | success | success | success | success | success | success |
| T5 Separate confirmed and provisional bronze | success | success | success | success | success | success |

The controls held steady. On the Rust page, both awards are at their ceilings with six of six and one of one checks. On the OpenFGA workflow, the CI speed bronze is unqualified and the CI reliability bronze is provisional with three missing results. A badge alone cannot prove the underlying checks ran.

## Usability and delight

Scores run from 0 to 4. A 2 means success with effort and a 3 means success with rough edges.

| Dimension | G | H | I | Earlier | J | K | L | Revised |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| U1 Answer first | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| U2 Reader’s language | 2 | 1 | 1 | **1** | 3 | 3 | 3 | **3** |
| U3 Recognition over recall | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| U4 Hierarchy and scent | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| U5 Data integrity | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| U6 Consistency | 3 | 3 | 3 | **3** | 3 | 3 | 3 | **3** |
| U7 Wayfinding and control | 3 | 3 | 3 | **3** | 3 | 3 | 3 | **3** |
| U8 Honest states | 2 | 1 | 1 | **1** | 3 | 3 | 3 | **3** |
| U9 Accessibility | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| U10 Density and responsiveness | 2 | 1 | 1 | **1** | 3 | 3 | 3 | **3** |
| J1 First impression | 2 | 2 | 2 | **2** | 3 | 3 | 3 | **3** |
| J2 Feel of use | 2 | 2 | 2 | **2** | 2 | 2 | 2 | **2** |
| J3 Progress and pride | 3 | 3 | 3 | **3** | 3 | 3 | 3 | **3** |
| J4 Voice | 2 | 2 | 1 | **2** | 3 | 3 | 3 | **3** |

The earlier panel recorded 13 major or catastrophic observations, including repeated reports of the same issues. The second panel recorded none. The following priorities group related findings.

| Priority | Dimension and evidence | Response |
| --- | --- | --- |
| 4 | U8. The earlier catalog gave the same repair advice for failed and unmeasured work. | Give a separate action for each decision, including collection of missing evidence. |
| 3 | U1, U2, U10. Readers had to interpret hashes and levels. Pending overflowed a phone by 274 pixels. | Lead with the requirement, count and human names. Keep the approved edition visible and disclose the supporting record on demand. |
| 2 | U8. All three new readers still saw repair advice alongside zero failed tests. | After the panel, change the example adapter to recommend checking discovery and selection. Test the published card against the measured counts. |
| 2 | U9. Both verification views retain a small target and a moderate landmark warning. | Check the controls at the 24 pixel minimum and inspect landmark coverage. |
| 2 | U3, U5, U10. The control reports leave the 20 of 44 comparison group implicit, repeat paths on phones and give little proof for CI speed. | Explain ranking eligibility, shorten workflow headers and show available evidence next to each award. |
| 1 | U6. The Rust summary and score table style the same award differently. | Reuse the award treatment when updating the table. |

The next three opportunities for delight, in order, are to show the remaining gap beside a missed threshold, let a reviewer copy the clause and edition together with confirmation, and share a compact summary of earned awards. A precise gap should come from structured verifier output. Parsing an English reason in the UI would make the result fragile.

## How to interpret the evidence

The earlier capture used `90249e00` and the revised capture used `3e9f6133`. Both used the same four decisions. The new projection exposes more facts. Only the verification report changed. We reused the Rust and OpenFGA captures as controls. Each set includes 390 and 1280 pixel widths in light and dark themes, desktop full pages and metrics. The [earlier](evidence/portable-ux-2026-12-13/before-render.sha256) and [revised](evidence/portable-ux-2026-12-13/after-render.sha256) inventories identify the full inputs. This directory retains representative images.

The [earlier metrics](evidence/portable-ux-2026-12-13/before-metrics.json) and [revised metrics](evidence/portable-ux-2026-12-13/after-metrics.json) show the desktop catalog shrinking from 1,603 to 1,262 pixels high and pending from 2,143 to 800 with disclosures closed. Mobile overflow on pending fell to zero. Small targets in the catalog fell from four to one. Neither verification view had a serious axe finding.

Both browser probe runs passed 203 stories in four views. The stories exercise the shared report. Separate browser checks cover the example, keyboard navigation, disclosure and handbook. The panel judged screenshots. It did not test unprompted discovery, human comprehension, screen readers or interaction speed. The later wording fix is outside the panel scores.

## Replay the verdict

From the repository root with the draft verifier on your path, run the following commands. The receipt records the panel calculation. It cannot independently authenticate the reviewers or reconstruct missing captures.

```sh
study=docs/audits/evidence/portable-ux-2026-12-13
python3 -B verification/product/design/panel.py "$study/panel.json"
seikika-verify verify standards/design-panel.yaml "$study/panel.json"   "$study/panel-receipt.json" --profile standards/design-panel.contract.yaml --json
```

Compare the output with the [medians](evidence/portable-ux-2026-12-13/medians.json) and the [recorded decision](evidence/portable-ux-2026-12-13/panel-decision.json).
