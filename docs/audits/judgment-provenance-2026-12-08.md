# Rule and assessment provenance audit, 2026-12-08

The implemented trace puts the recorded evidence next to the definition. The two paths meet at the evaluation and lead to the displayed result. The Trace button and Close action use the same dialog on desktop and sheet on mobile.

## Readers and tasks

| Reader | Task | Evidence of success |
|---|---|---|
| Seikika maintainer | Investigate a rule result | Outcome, recorded evidence, and the check that interprets it |
| Platform owner | Read a result supplied by another portal | Publication name, viewing portal, and recorded standard version |
| Assessor | Inspect an assessment judgment | Assessor, date, recorded rubric revision, and available citations |
| OpenFGA reader | Inspect a missing observation and return to the result | Honest missing state, an accessible opening control, and focus returned after Close or Escape |

## Alternatives

Three independent reviewers used [the design audit rubric](../design/design-audit.md) and the artboard captures. The vectors below follow rubric order. The Chromium probe checked 27 states across the three alternatives, three examples, and widths of 768, 390, and 320 px. It reported zero sideways overflow and zero serious accessibility violations.

| Alternative | Reviewer | U1–U10 | J1–J4 |
|---|---|---|---|
| Connected graph | A | 4 3 2 3 3 4 3 3 3 3 | 4 2 1 3 |
| Connected graph | B | 4 3 2 4 3 3 3 3 3 3 | 4 3 1 3 |
| Connected graph | C | 4 2 3 3 3 4 3 4 3 3 | 3 1 1 3 |
| Connected graph | Median | 4 3 2 3 3 4 3 3 3 3 | 4 2 1 3 |
| Inline trail | A | 4 3 2 3 3 4 2 3 3 4 | 2 1 1 3 |
| Inline trail | B | 4 3 2 3 4 3 2 3 3 4 | 2 2 1 3 |
| Inline trail | C | 4 2 3 2 3 4 1 4 3 4 | 2 0 1 3 |
| Inline trail | Median | 4 3 2 3 3 4 2 3 3 4 | 2 1 1 3 |
| Two-column receipt | A | 4 4 4 4 4 4 2 4 3 4 | 3 1 2 4 |
| Two-column receipt | B | 4 3 3 4 4 4 2 4 3 4 | 3 2 1 3 |
| Two-column receipt | C | 4 3 4 4 4 4 1 4 3 4 | 3 0 1 3 |
| Two-column receipt | Median | 4 3 4 4 4 4 2 4 3 4 | 3 1 1 3 |

All three reviewers chose the receipt's evidence and definition panels with the graph's explicit Close action. The receipt let readers name the publisher and viewer in the federated case and identify actual source paths in the assessment. Reviewers asked for a visible Trace label, a recorded-version test case, and proof that focus returns to the same result.

| Priority | Finding | Change |
|---|---|---|
| High | A citation count could leave readers without a specific reference. | Show a citation on the evidence node and reveal all published references when it is selected. |
| High | A portal name without a role left readers to infer who supplied the result. | State which portal published the result and which portal displays it. Read the version from the publishing portal's standard. |
| High | The graph's control was clear to close, while the icon alone left the opening action implicit. | Label the icon Trace, keep Close visible, and test opening and focus return using a keyboard and touch. |
| High | A historical assessment could be read against a revised rubric question with the same criterion ID. | Show the recorded revision and identify current-only guidance. Preserve stale or same-assessor review qualifications. |
| Medium | An unavailable observation or a waiver needs context. | Show any diagnostic from the published check and explain when an active waiver changed a failed result. |

## Rendered implementation

The first blind review of the built portal identified one severity 3 finding. The evidence cards gave little indication that readers could open the full references. All three reviewers also found that the rule outcomes were low on the page, the all-unrun OpenFGA list used failure language, and narrow workflow paths could break into short fragments.

The next build gave reference cards an explicit count and action, brought rule outcomes above the rationale, and gave unrun results their own heading. Workflow names take a full row on mobile, with the outcome and Trace underneath. The dialog has a wrapping title, a Close control that stays visible when references scroll, and keyboard order that follows the displayed path.

| Round | Reviewer | U1–U10 | J1–J4 |
|---|---|---|---|
| First implementation | A | 2 3 3 3 4 3 4 3 3 2 | 3 3 3 3 |
| First implementation | B | 2 3 3 3 4 3 3 3 3 2 | 3 3 3 3 |
| First implementation | C | 2 3 3 3 4 3 4 3 3 2 | 3 3 3 3 |
| First implementation | Median | 2 3 3 3 4 3 4 3 3 2 | 3 3 3 3 |
| Refined implementation | A | 3 3 3 3 4 3 4 4 3 3 | 3 3 3 3 |
| Refined implementation | B | 3 3 3 3 4 3 4 4 3 3 | 3 3 3 3 |
| Refined implementation | C | 3 3 3 3 4 3 4 4 3 3 | 3 3 3 3 |
| Refined implementation | Median | 3 3 3 3 4 3 4 4 3 3 | 3 3 3 3 |

| Task | Result from the final panel |
|---|---|
| Seikika rule | Readers found the failed complexity check and opened both recorded references. The report shows complexity 52 and 38 against a bound of 30. |
| Federated rule | Readers identified Commerce as publisher, Engineering as viewer, and Delivery standard 2.1.0 as the applied definition in the versioned fixture. |
| Assessment | The Seikika fixture supplied the assessor, date, record, and 14 cited paths. It had no recorded rubric revision. A pinned fixture exercised an exact revision and a matching link. A historical fixture exercised a mismatch and missing evidence. |
| OpenFGA unrun rule | Readers identified the missing GitHub Actions observation and returned to the same workflow result. The captures and focus notes show that the row stayed in place. |

The captured implementation covered six cases across desktop and mobile, with light and dark at 1280 and 390 px and light at 320 px. All 30 captures had zero serious accessibility violations and zero horizontal overflow. Chromium recorded focus return in all 30 cases after Enter and Escape on desktop or tap and Close on mobile. The portal regression suite also covers a long entity ID, historical and unversioned assessments, stale reviews, and waived rules. [Browser contract](../../npm/report-ui/scripts/portal-judgment-provenance.mjs)

The final panel found no severity 3 or 4 interface findings. Remaining suggestions were to make the quiet action more prominent, repeat the result at the top of the dialog, and improve scanning for very long citation lists. The current trace keeps the primary verdict on the host page, places the graph behind a quiet control, and keeps Close available while the citation list scrolls. The assessment's missing revision is a property of the record. These rounds used independent agent reviewers and browser probes.
