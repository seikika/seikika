# What we learned shipping Seikika 0.12

*Status:* Implemented for the release ledger. Inspection scheduling is under trial.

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

## Sources

- [Delivery record and operator account](../../.seikika/release-retrospectives/reviews/686.json)
- [Version Packages history](https://github.com/seikika/seikika/pulls?q=is%3Apr+is%3Amerged+head%3Achangeset-release%2Fversion-packages)
- [Experience requirement](../../experiments/benchmark-authoring/experience.yaml)
