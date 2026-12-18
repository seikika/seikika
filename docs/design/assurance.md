# What we learned shipping Seikika 0.12

*Status:* Implemented for the release ledger. Inspection scheduling runs in CI. The proposed release holds remain advisory.

This record covers the box, its external measurement tools and the independent verifier.
Use this record when changing standards, evidence, product research or delivery.
[The release](https://github.com/seikika/seikika/pull/686) shipped on 13 December 2026.
The operators own the [review history](../../.seikika/release-retrospectives/).
OpenClauseSpec is a public working draft. Interoperability is demonstrated.
Independent adoption and demand are open questions.

## What to preserve

1. **Start inside a repository.** Publish the same clause bytes, ID and evidence
   contract when a second team adopts a local practice. Different thresholds can
   share facts. A changed fact meaning needs a new contract. Keep explanations,
   worked examples and recovery instructions discoverable beside the requirement.
2. **Make the direction of dependencies enforceable.** The format knows nothing
   about portal kinds, phases, scorecards or runtime scheduling. A producer
   measures. The verifier takes bytes and an explicit trust decision. The CLI
   handles files, commands and transport. Storage, policy, identity, rendering
   and projections belong to consumers. Preserve the option of an offline report
   and an independent reader. See [the charter](../../openclausespec/CHARTER.md).
3. **Show an outsider a real example first.** OpenFGA v1.23.0 had 1,141 of
   1,304 checks passing, 97 failed and 66 unrun. That historical view cannot
   establish live CI health. Lead with scope, denominator, gaps and a path to
   evidence. Distinguish reducing failure volume from advancing a track.
   A percentage of checks passed cannot establish product quality. Separate
   work from the standards used to judge it. Show unknowns and unassessed
   items explicitly. Preserve risk, coverage and freshness separately.
4. **Try the task before judging the tool.** Use the [benchmark protocol](dx-benchmarks.md).
   Register outcomes and controls first. Give fresh participants the same
   realistic task, including the strongest existing approach and plain tools.
   Isolate the arms, mask identities during adjudication and reveal them only
   after grading. Retain artifacts, time, cost, failures and dissent. Check a
   second change by a fresh operator to test transfer. A scenario imagined
   while reading a skill does not establish that the skill works.
5. **Treat professional input as evidence with provenance.** Product direction
   here draws on the founder's conversations with colleagues and peers.
   Preserve that context. It does not give us participant counts, consent to
   publish names or direct observations of these tasks. Distinguish reported
   advice, direct use, simulations and instrumented outcomes. Independent
   sessions using one model can share bias. Never count them as people.
6. **Keep the maintenance test.** Ask what remains useful with annual upkeep.
   The plain-agent arm challenged the value of tool advice and ecosystem
   discovery. We removed these and workflow sampling from core. Require
   demonstrated additional value before restoring tool-specific knowledge.
   Prefer a connector or an existing evidence format. Add a decision guard
   only for an active, consequential invariant. Link superseded decisions
   to the current clause and retire duplicate checks.

## Evidence that changed our minds

[The portfolio audit](../audits/portfolio-2026-12-13.md) separates product gaps
from missing evidence. In [the mobile follow-up](https://github.com/seikika/seikika/pull/692)
two panels of three agents saw identical snapshot data. On 390 px screens
OpenFGA's headline moved from 561 to 408 px and Seikika's from 510 to 313.
Answer-first improved from 3 to 4. Density stayed at 2. The 836 browser
views passed while reviewers still flagged buried desktop links, competing
priorities and missing historical sources. Keep those findings visible.
Capture the missing revision at publication. Never reconstruct it in the UI.

## Where our own factory failed

The 0.10, 0.11 and 0.12 releases needed recurring document and judgment
repairs. In 0.12 we fixed 51 old page references and 11 stale assessments,
then version generation exposed five more. One summary quoted by a second
assessment nearly broke that assessment. Use byte identity for replay and
separately decide which claims a change puts in doubt. Retain the original
judgment, author and opening date. Never silently renew it.

Publication of 0.12 needed a separate verifier workspace, npm intent, an
exact Cloudflare approval and a temporary predecessor for the changed
combined manifest. The operator session lost visibility while automation
continued. On resumption the initial status was wrong until checked against
GitHub. Always query current evidence before answering. A green build alone
cannot establish a working installation, live example or successful handoff.
The release owner checks each lane against the authorized revision and
records unknowns and interventions even when the release ultimately succeeds.

## How to inspect the work

The [handbook](../../standards/README.md) is the control plan. Each clause
states an obligation. The guide names its scope, owner and reopening trigger.
The evidence contract names the measurement. The local planner decides when
to ask, who should look and how much capacity to reserve. An independent
reader can decide the same facts without knowing any of this scheduling policy.

Treat a release as one lot. A process signal can tell us to investigate
before shipment. A release decision must still address that particular build.
We borrow that distinction from the NIST handbook. We do not estimate a
population defect rate from our rotating selection. Historical baselines and
control limits need a stable metric, adequate history and comparable cohorts.

| When | What to do | What the result can establish |
| --- | --- | --- |
| Each change | Match changed and removed paths against guides. Run cheap CI sensors. Inspect affected decisions when introducing a new implementation. | PR artifact `inspection` records demand. An assigned check is still unknown. |
| Weekly sample | Daily surveillance shows this week’s human and agent selections alongside routine sensors. Carry missed work with `--carry`. | A fresh pass covers that revision and clause. Rotation alone cannot establish quality. |
| Monthly independent audit | Select a critical clause, including those normally measured by software. Use a separate reviewer and a month-bound subject. | The operator must verify independence. A matching name pair or ordinary sensor receipt cannot clear an audit. |
| Before shipping | Compare to the previous release, include security and behavior even on a quiet release, investigate unmapped changes and critical gaps. | The shadow plan lists holds. Existing CI gates remain authoritative during calibration. |
| On an incident | Name each implicated clause. Reserve a human investigation first. Preserve the failed revision and reproduce on the repair. | No routine sample, budget increase or later pass on a different revision erases the failure. |
| After delivery | Reconcile the independent release roster and record an accountable review. Test the previous action. | A failed launch can have a complete retrospective. An unexplained green launch is still due. |

Run from a clean, committed checkout with the project Python dependencies.

```sh
python3 -B verification/guide inspect --phase change --base origin/main
python3 -B verification/guide inspect --phase sample --day 2026-12-14 > /tmp/week1.json
python3 -B verification/guide inspect --phase sample --day 2026-12-21 --carry /tmp/week1.json
python3 -B verification/guide inspect --phase audit --day 2026-12-14
python3 -B verification/guide inspect --phase release --base v0.12.0
python3 -B verification/guide inspect --phase incident --incident module-review --case example-7 --human-minutes 0 --enforce
```

The last command should fail pending investigation. The initial planning
allowance per invocation is 30 agent minutes and 20 human minutes. A slot
reserves five and twenty minutes respectively. These are hypotheses. Compare
estimates with measured review time and cost before scaling. The planner
does not dispatch anyone or spend tokens. Zero reserved professional time
for sensors does not imply zero compute cost. A second invocation does not
share a budget with the first.

For a stable roster, each nonempty role gets at least one selection each week.
Above 52 controls for a role, the planner spreads the extra selections over
52 weeks so every control comes up at least once. For example, 53 agent
controls require one week with two selections. A five-minute budget funds
one and leaves the other visible as deferred. Use `--carry` to keep unmet
demand on the next plan. A selection records work due, and a verified
receipt records its outcome.

### Decide what to fund

Compare `demandMinutes` with `minutes` by role. Start with mandatory work
and known failures. When a critical sensor fails, the next step is a human
investigation. Retain the failed receipt. Deferred work still counts as
demand. A zero-minute budget changes the queue and leaves every hold intact.
Use `--phase incident` to investigate a specific report outside the schedule.

The daily surveillance artifact contains a weekly plan and a monthly plan.
They show work due for that revision, with separate budgets. Do not add daily
snapshots together or treat a repeated assignment as a completed review.
Owners can feed a prior sample plan to `--carry`. Non-sensor work without a
verified result keeps its first due date. The new plan checks the current
revision again. A prior plan supplies no passing evidence. A weekly pass
expires after seven days. Unresolved failures stay visible on that revision.
Keep trusted receipts and owner backlogs outside candidate-controlled CI.

For a monthly audit append `audit YYYY-MM` and a newline to the revision
line in the subject, using the UTC month of the plan. Include
`"review": {"author": "owner-id", "reviewer": "auditor-id"}` alongside
the trusted history row's slug, edition, date, subject and receipt. The
operator authenticates both identities and checks conflicts before admission.
The planner checks only distinct identifiers, month and receipt binding.
In December 2026 the selected control is permissions. In rehearsal a synthetic
pass with a missing reviewer or the author's own ID left that decision open.

### Admit evidence

To exercise a real decision use the handbook's trusted `--history FILE` and
the verifier on PATH. The subject file must contain the output of
`git rev-parse HEAD`, including the final newline. For an incident,
append a second line such as `incident example-7` with a final newline.
A routine receipt cannot clear an incident on the same revision. Use
`seikika-verify measure` with `--profile` pointing to the guide's contract.
A matching fact name alone cannot establish the measurement procedure.
Preserve the work, reviewer
and method alongside the receipt. An operator admits only evidence relevant
to that revision and task. An edition mismatch, different subject or future
date cannot count. A conflicting failure wins. A receipt can authenticate
bytes without proving that its author acted independently. Use a fresh
incident revision and retain a separate investigation record. Never supply
the candidate's own ledger as trusted release evidence.

The consumer reads the checked-out guides. Its proposed holds are advisory
in CI. Use `--enforce` to rehearse them locally. Before enforcement, freeze
the policy separately from the candidate, connect actual sensor receipts
and compare missed defects and review time across releases. Keep the
existing release checks until their replacements catch the same regressions.
The main portal still reads existing assessments. New release
accounts use the [clause](../../verification/standards/release-learning.yaml)
directly. Avoid creating any parallel rubric for this path.

## What changed the release decision

A rehearsal against 0.12 found 28 stale judgments. The legacy gate would
require all 28 refreshed. Eighteen were demonstrably documentation link
edits, including eight existing failures and three uncertain results. The
new bridge retains them verbatim and requires ten rechecks. A change to
the API implementation and an earlier telemetry rubric were among those
ten. This measures review demand on one checkout. It cannot establish
minutes saved or a long-term escape rate.

## Sources

- [NIST on acceptance sampling](https://www.itl.nist.gov/div898/handbook/pmc/section2/pmc21.htm)
- [NIST on control charts](https://www.itl.nist.gov/div898/handbook/pmc/section3/pmc3.htm)

- [Delivery record and operator account](../../.seikika/release-retrospectives/reviews/686.json)
- [Version Packages history](https://github.com/seikika/seikika/pulls?q=is%3Apr+is%3Amerged+head%3Achangeset-release%2Fversion-packages)
- [Experience requirement](../../experiments/benchmark-authoring/experience.yaml)
