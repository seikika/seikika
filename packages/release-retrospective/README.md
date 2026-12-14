# Release retrospectives

[Review evidence from a release](https://seikika.com/packages/release-retrospective/).

This standards package covers one maintainer practice. Every authorized release gets a retrospective using delivery evidence and the operator's judgment. A failed publication gets the same review as a successful one. A candid account of a difficult release can pass all three criteria.

The package uses Seikika's existing runner, expected inventory and lifecycle rubric. A team's release system owns enrollment. A person or agent who observed the release owns the judgment. The package changes no publication settings.

## Apply the standard

Include this directory as a package in your portal. Set `with.evidenceCommand` to a command that emits one attempt per line in the format in [the fixture](tests/fixtures/release-attempts.ndjson). Use a stable entity ID across retries. The record's `hash` is the first 12 lowercase hexadecimal digits of a content digest. Keep observed timings and outcomes in `delivery` so a change to that evidence reopens the relevant judgments.

Supply a portal-relative `expectedInventory` file containing `{"subjects":["release:demo/12"]}`. Construct it from the system that authorizes releases, independently of review files. The ordinary report checks this roster. The audit lifecycle plan names each unresolved criterion for each observed release. Use both checks so a lost observation cannot hide an obligation.

The review brief asks what required intervention, what the team should repeat or change, and whether the previous improvement helped. Explain your answers and cite the PR or run. A first release can explain why it has no previous action to evaluate. A passing verdict records that the question has been answered. The operator's account carries their judgment about release quality.

## Seikika's pilot

The GitHub adapter enrolls each same-repository Version Packages PR merged into main beginning with #271. A mixed release counts once, as does a release with only npm changes. Closing a PR without merging creates no obligation. Each merge and the daily read-only audit reconcile the cohort. The job runs separately from publication.

From the checkout root, use Node 24, authenticated read access through gh, and Seikika 0.4.0 or later with its runner connector on PATH.

```sh
node scripts/retrospectives/github.mts
node scripts/retrospectives/audit.mts
seikika assess brief release:seikika/seikika/271 --portal .seikika/release-retrospectives
```

1. Inspect the merge and publication runs. Candidate minutes span PR creation to merge and include human approval. The audit follows Rust and GitHub Release recovery dispatches back to their original runs. It also links the Pages dispatch to the tagged or recovered release and checks that it deployed the same revision. Verified distribution measures merge to the public image and installer checks, or to the registry smoke for an npm-only release. A mixed release reports its npm check separately. Stable docs measure merge to the linked Pages deploy. A lane stays unknown until its check succeeds. A later Version Packages merge has its own record, even if it repairs an earlier release. The audit keeps the original measurement for older archives and counts reruns from the linked GitHub records. Manual repairs without a recorded link still need operator evidence.
2. Record the assessor, UTC date, verdicts and reasons in the file named by the brief. Include an owner and link for a proposed change, or say why the current practice should continue. Mention the previous action in the next retrospective.
3. Preserve the reviewed measurements so workflow retention cannot erase the evidence. Copy the matching record's revision, lane selection and observed workflow runs into the archive, then commit it with the assessment through a reviewed PR. Replace 566 in the command with the PR you reviewed. Freeze a snapshot only after checking expected lanes and documenting any failure or missing evidence. If a later recovery changes the conclusion, remove the archived snapshot locally, reconcile, document the recovery and review the updated evidence in a PR.

```sh
jq 'select(.data.id == "seikika/seikika/566") | .data |
    {revision, runs: .delivery.runs} +
    (if .delivery.lanes then {lanes: .delivery.lanes} else {} end)' \
  .seikika/release-retrospectives/attempts.ndjson > .seikika/release-retrospectives/archive/566.json
node scripts/retrospectives/github.mts
node scripts/retrospectives/audit.mts
```

The maintainer group owns each review. The deadline is the end of the second Monday–Friday UTC day after the last observed publication or linked docs run finishes. For unknown or in-progress publication use the merge as a provisional starting point so a broken release remains visible. The audit names missing reviews immediately and exits unsuccessfully once overdue. Completing one late clears the outstanding work and retains the late outcome. Missing inventory, invalid evidence and collection errors also fail the audit.

After three releases, maintainers should compare on-time coverage with candidate time, publication time, interventions and recurring repairs. Keep or revise the questions and review window in a PR. Use the first three accounts to decide whether the standard helped change release practice. Approval wait and active operator effort are different measurements.

Run `node --test scripts/retrospectives/pilot.test.mts` to rehearse the omission, coverage and deadline cases with the installed CLI.
