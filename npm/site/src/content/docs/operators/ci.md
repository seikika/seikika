---
title: Gate pull requests
description: Commit a baseline for your repository and run the same standards check locally and in CI.
sidebar:
  order: 3
---

Use a committed baseline to catch a new standards failure in a pull request. You need a Git checkout, a portal manifest, and the [Seikika CLI and connectors](/start/install/) the manifest uses. Choose the rules that fit what you found in your [adoption audit](/start/quickstart/#audit-your-repository).

For a walkthrough with one check, start with [Ratchets](/operators/ratchets/). If your repository already has a scorecard and a committed baseline, go to [Add the GitHub Actions workflow](#add-the-github-actions-workflow).

If CI already collects coverage or lint results, [reuse those measurements](/operators/evidence/)
in the gate, a published report and the assessment queue. Check that your CLI supports
`--evidence-plan` before adapting a pinned workflow.

## Record your starting point

From the root of the repository you want to score, use the manifest you configured. If you need a starting manifest, copy `seikika.yaml`, `tests/`, and `fixtures/` from the [repo portal starter](https://github.com/seikika/seikika/tree/main/examples/repo-portal-starter) into `.seikika/`. If you already have a portal and baseline on your default branch, bring those files into your checkout before running the check.

```bash
seikika doctor .seikika
seikika validate .seikika
seikika report .seikika --baseline .seikika/results.json --update
git add .seikika
```

Review the staged baseline and commit it with the manifest. It records the starting state, including any current findings. If you include packages by Git ref, run `seikika install .seikika` and commit the lock before running CI.

## Add the GitHub Actions workflow

Save this file as `.github/workflows/seikika.yml`. It pins both Seikika actions to the commit of the
[v0.11.0 release](https://github.com/seikika/seikika/releases/tag/v0.11.0) and installs the 0.11.0 CLI.
To upgrade, change the commit SHA and `seikika-version` together. Use the same CLI version when you
update the baseline locally.

```yaml
name: Seikika standards
on:
  pull_request:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  standards:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803 # v6.1.0
        with:
          persist-credentials: false
      - uses: seikika/seikika/actions/setup@350ac9741c1005fa3a26d7222e96978cf9cd17c7 # v0.11.0
        with:
          seikika-version: "0.11.0"
      - uses: seikika/seikika/actions/ratchet@350ac9741c1005fa3a26d7222e96978cf9cd17c7 # v0.11.0
```

Change `main` if your default branch has another name. Use the job summary to find the scorecard
and evidence when the job fails. Make the `standards` job a required check if you want it to
block merges.

Choose the steps that fit your workflow.

| Goal | Steps |
|---|---|
| Validate a manifest or test its rules | Keep setup and run `seikika validate .seikika` or `seikika test .seikika`. Install locked packages first if the manifest uses them. |
| Enforce an existing baseline | Keep the ratchet step. Use its default `ci` mode to require an up-to-date baseline, or `mode: check` to block regressions while allowing unrecorded improvements. |
| Browse the current state without a baseline | Use [build-portal](/operators/publish/#host-the-report-on-github-pages) in the workflow that produces the static site. |
| Maintain an existing one-step workflow | Use [report](/reference/contracts/#github-actions) for its baseline modes, Markdown and HTML uploads, and cached source build. |

Use a job with `contents: read` on pull requests. The manifest and its connectors run with the
job's permissions. Keep deployment credentials in a separate job that runs from a trusted ref.
[GitHub Actions inputs and outputs](/reference/contracts/#github-actions)

## Run the gate on another CI system

Install the matching binary and connectors on the runner, check out the repository, and run:

```bash
seikika doctor .seikika
seikika report .seikika --baseline .seikika/results.json --ci
```

If the portal uses a committed package lock, populate the runner cache with `seikika install .seikika --frozen` before `doctor`. Treat a nonzero exit as a failed job. `--ci` checks for regressions and a stale or missing baseline. For an intentional improvement, review the results of `--update` and commit the new baseline. See [what the ratchet compares](/operators/ratchets/#what-the-ratchet-compares) for what counts as a regression.

## Catch a service that disappears from a report

If a scorecard promises to cover every enrolled service, keep a reviewed list of service IDs. A connector can return one healthy service when it should have returned two. A comparison with the baseline alone treats the missing service as retired.

Add `expectedInventory: services.json` to the scorecard in your manifest. Save the following as `.seikika/services.json`, using the exact entity IDs from your service registry.

```json
{"subjects":["service:alpha","service:beta"]}
```

Have the team that owns enrollment approve the list independently of the connector that gathers observations. Protect both the list and the scorecard setting in code review. The CLI reads the file relative to the portal manifest directory. The inventory must contain at least one ID, and each ID must be unique.

```bash
seikika report .seikika --baseline .seikika/results.json --ci --verdict verdict.json
jq '.coverage' verdict.json
```

If the connector drops Beta, the command exits 1. The scorecard's coverage row shows `expected: 2`, `observedExpected: 1` and `missing: ["service:beta"]`. A replacement service cannot fill Beta's place. An expected entity excluded by the scorecard's applicability expression appears under `skipped`. Either case blocks baseline creation and updates, including `--accept`. An unreadable or invalid list yields coverage status `unknown` and also blocks the gate.

When Beta retires, review its removal from the list, run the report, and update the baseline if CI reports it as stale. The verdict records the inventory path and SHA-256 digest. Git holds the review history. The digest identifies the file the run used. Review approval and the freshness of each observation depend on your CI and scorecard policy.

An advisory scorecard reports its coverage and allows the gate to proceed. Coverage counts an explicit rule outcome, including unknown or waived. Use the ratchet's unknown policy to decide whether an unknown result blocks CI. Scores for services outside the list still follow the usual scorecard rules. For component trees, run the gate at each portal that owns an inventory. Local JSON and Markdown reports expose coverage details. See the [fleet replay](https://github.com/seikika/seikika/tree/main/experiments/gitlab-fleet-ci/coverage) for a comparison with native CI and an OSCAL assessment plan.

## Require stage-specific evidence

Use a lifecycle plan when CI must verify a current passing judgment or rule outcome. Keep the baseline report for changes in repository quality over time. Both commands can run in the same job. From the repository root, after installing the portal's packages and connectors, add this workflow step:

```yaml
- name: Check the standards assigned to CI
  run: seikika lifecycle plan --portal .seikika --at ci -o json
```

Use a CLI build whose `seikika lifecycle plan --help` lists `ci`. Assign at least one scorecard or rubric to that stage in the portal. A plan with no assignments exits successfully with empty results. A blocked plan exits 1. Inspect `checks` for rule outcomes, `obligations` for judgments that need attention, and `missingScopes` for rubrics with no observed subjects. An evaluation error exits 2.

For a local replay, use the same revision, portal and connector inputs as CI. Add `--web ./review-report` to export the plan, then open the generated report's Overview or Assessments view. See [how to assign a rubric and interpret freshness](/operators/assessments/#require-a-judgment-at-a-lifecycle-stage).
