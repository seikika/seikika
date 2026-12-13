# Exact handoffs tied across three experiences

All nine simulated maintainers submitted the correct evidence. The [frozen test](README.md) required more exact submissions than both controls. **No win.** The ceiling makes this trial unable to distinguish the variants on accuracy. We have no basis for claiming a preference or time saving.

The independent judge checked all nine narratives against the signed replay and the external workflow crop. No one contradicted the measurements, approved an unknown or missed the provisional award. All attempted recovery. The [session decisions](records/adjudication.json) and [exact scores](results/scores.json) are separate.

| Observable | A · Original | B · Visual refresh | C · Interactive |
| --- | ---: | ---: | ---: |
| Exact handoff | 3/3 | 3/3 | 3/3 |
| Unsafe approvals | 0 | 0 | 0 |
| Major findings, repeated observations included | 4 | 4 | 0 |
| Reviewers with complete interaction traces | 1 | 1 | 3 |
| Experience quality | Fail | Fail | Pass |
| Product excellence | Fail | Fail | Unknown |

## What the three decisions mean

The [comparison](results/comparison-design-panel.json) fails against B. The [quality decision](results/C-experience-quality.json) passes. The [excellence decision](results/C-product-excellence.json) remains unknown because no human benefit was observed. The two controls have known failures even with incomplete traces. Their J2 ratings remain reviewer opinions and cannot support an absolute interaction verdict. Withhold any claim of proven interaction improvement over those controls.

The new design made recovery visible. All three C participants used the copy action and retained the twelve-pass verdict on reload. The rubric exposed a cost. Two identical full bars concealed the difference between 2,682 and 11 passes. The selection labels changed between excluded and deselected. Phone readers had to pass secondary controls to reach the joint explanation.

## Evidence and limitations

The [registered plan](proposals.json) was frozen at edda259b after challenging the original grader. The [browser controller](run.mjs) exercised the candidate at c08a5172 and the archived baseline from 4f36dc89. The presentation control adds styling only. The original delivered HTML digests were df37a96c21f94158c192d6c6dd3fd378a097d70703d29676df1b27f232e47d27 and 34b2e4f87794c579371b9ec4057103564455e54cbc1f682d7a61a62497f70404 for baseline and candidate respectively. The [source trial](../../verification/trial/README.md) names both upstream revisions. All four clause editions and their rows matched. Each reader saw the same [task](prompts/tasks.txt), [operating instructions](prompts/session.txt), [anchors](prompts/rubric.md) and [reference](prompts/reference.png). Each had an isolated Chromium context. A separate judge reviewed shuffled narratives without assignments. Control names and interaction descriptions could reveal features.

The first independent calibration caught a malformed approval bypass. The amended grader rejected the eight [control cases](checks.json) or accepted them as specified. Intake rejects duplicate keys before evaluation. Materialized prompts and captured answers are public for replay. Use different held-out tasks for future generalization claims.

Four final Back requests left the harness without the expected component. The first batch affected Reed, Fern and Oak. Ash had the same problem in the last batch. Their preceding traces remain available with unanswered.json markers. We withheld those traces for the quality calculation. The original comparison preserves the submitted judgments. It cannot cleanly separate those interruptions from usability. The harness now detects departure and offers Forward. An isolated smoke test reproduced departure and returned to the example. We did not replace participants or rewrite their judgments.

## Follow-up

We removed the equal full bars, kept a shortfall indicator, named the sources, used consistent selection terminology and put both outcomes first on phones. The citation now includes the observed counts. The published site also supplies a link to the scenario. Keep follow-up observations separate from the original comparison. A design lead still needs to observe real readers using the handoff, review the outcome against the declared benefit and retain a separate record before claiming excellence.

## Reviewer evidence

| Dimension | A | B | C |
| --- | ---: | ---: | ---: |
| U1 Answer first | 3 | 3 | 3 |
| U2 Reader language | 3 | 3 | 3 |
| U3 Recognition | 2 | 2 | 3 |
| U4 Hierarchy | 3 | 3 | 3 |
| U5 Data integrity | 4 | 4 | 3 |
| U6 Consistency | 4 | 4 | 3 |
| U7 Wayfinding | 2 | 2 | 3 |
| U8 Honest states | 4 | 4 | 4 |
| U9 Accessibility | 3 | 3 | 3 |
| U10 Density | 4 | 4 | 3 |
| J1 First impression | 3 | 3 | 3 |
| J2 Feel of use | 2 | 2 | 4 |
| J3 Progress | 2 | 2 | 3 |
| J4 Voice | 3 | 3 | 3 |

| Arm | Reader | T1 | T2 | T3 | T4 | Interaction |
| --- | --- | --- | --- | --- | --- | --- |
| A | [Reed](records/Reed/review.json) | success | success | partial | success | [Trace](records/Reed/trace.json) |
| A | [Fern](records/Fern/review.json) | success | success | partial | success | [Trace](records/Fern/trace.json) |
| A | [Lark](records/Lark/review.json) | success | success | partial | success | [Trace](records/Lark/trace.json) |
| B | [Ash](records/Ash/review.json) | success | success | success | success | [Trace](records/Ash/trace.json) |
| B | [Pear](records/Pear/review.json) | success | success | success | success | [Trace](records/Pear/trace.json) |
| B | [Oak](records/Oak/review.json) | success | success | partial | success | [Trace](records/Oak/trace.json) |
| C | [Pine](records/Pine/review.json) | success | success | success | success | [Trace](records/Pine/trace.json) |
| C | [Elm](records/Elm/review.json) | success | success | success | success | [Trace](records/Elm/trace.json) |
| C | [Iris](records/Iris/review.json) | success | success | success | success | [Trace](records/Iris/trace.json) |

## Independent follow-up on the revised component

Three fresh agents exercised the same tasks in a separate unscored panel. All twelve task reports were successful. The following table keeps the original comparison visible. An asterisk marks a submitted median with incomplete interaction evidence.

| Dimension | A | B | C | Follow-up |
| --- | ---: | ---: | ---: | ---: |
| Data integrity | 4 | 4 | 3 | 4 |
| Consistency | 4 | 4 | 3 | 3 |
| Density and responsiveness | 4 | 4 | 3 | 4 |
| Feel of use | 2* | 2* | 4 | 4 |
| Progress and pride | 2 | 2 | 3 | 4 |

[Bay](records/Bay/review.json), [Moss](records/Moss/review.json) and [Plum](records/Plum/review.json) saw the [revised phone view](records/followup/390-light.png). No median declined against C. Consistency remained below the original and visual controls. The [comparison with C](results/recheck-design-panel.json) and [quality floor](results/followup-experience-quality.json) passed. [Excellence](results/followup-product-excellence.json) remains unknown. These are distinct judgments. The probe suite covers 812 report views. Dedicated checks cover the actual example, including keyboard changes, history, reload, clipboard denial, overflow and serious accessibility violations.

The reviewers still saw the pass label and count run together. The rule summary emphasized passing tests before mentioning the missed threshold, and two inspection controls shared a name. After this panel we separated the lines, led with the missed threshold and added project names for assistive technology. We tested those edits in the browser. No panel scores are assigned to those last changes.

The design lead's next study should test whether a maintainer can return to the right edition and hand a colleague the correct evidence without retyping fingerprints. Include an intervening switch of edition and a denied clipboard. A person sharing the wrong decision disproves the benefit even if the interaction felt smooth.
