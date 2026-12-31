---
title: Review a fleet with GitHub Agentic Workflows
description: Test a Seikika review request locally, check the compiled workflow and verify the evidence that comes back.
---

A passing payment test can miss a duplicate debit after a retry. As a portal
operator, you can check the test run for every repository and ask a reviewer
whether the test covers the incident. Keep both results so the reviewer can
flag a gap even when continuous integration (CI) passes.

The [workflow template](https://github.com/seikika/seikika/blob/main/examples/github-fleet/workflows/fleet-review.md)
uses GitHub's [DeterministicOps pattern](https://github.github.com/gh-aw/patterns/deterministic-ops/).
Seikika scores measured facts and prepares the review questions. The agent
returns proposed answers. The local example uses synthetic services and
saved answers. It never dispatches a workflow or calls a model.

## Check the integration locally

Start at the root of a [Seikika source checkout](https://github.com/seikika/seikika)
on Linux. Install the [Seikika CLI](/start/install/) on your PATH. Use the
repository's Rust toolchain, Bash, GNU coreutils, jq and the
[GitHub Agentic Workflows CLI](https://github.com/github/gh-aw/releases/tag/v1.4.8)
version 1.4.8. Run `cargo fetch --locked` once if the dependencies are missing.

```bash
bash examples/github-fleet/interop.sh
```

Expect a pass for one Orders assessment and another for three fleet
assessments. The test also rejects a renamed input, extra answers and a
response from an earlier run. The first line gives a private output
directory. In that directory, compare the following files.

| File | What to check |
| --- | --- |
| `fleet-review.lock.yml` | The compiler kept the service choice, Seikika request ID and upload limits. |
| `orders/agent/review.json` | Only Orders appears in the selected briefs. |
| `orders/responses.json` | The sample answer echoes the request ID and cites the test and runbook. |
| `orders/fleet/check.json` | Orders has a fresh assessment that fails the cutover question. The other services remain unassessed. |

If compilation stops, inspect `compile.log` and compare the installed
compiler version. A new lock can flag credentials that a hosted engine
would need. You can run the [fixture rehearsal](https://github.com/seikika/seikika/tree/main/examples/github-fleet)
with `bash examples/github-fleet/run.sh` without the GitHub extension.

## Adapt the template

### Inspect each repository

Choose the expected repositories and commits independently of the jobs
that report results. Collect the required workflow IDs, events and attempts.
If a job starts another workflow, follow that run to its conclusion.
An unavailable result stays unknown. Stop if the collected roster omits a
repository.

Keep the [observation plan](/operators/observations/) and its trusted digest
with the controller. Use the same plan for scoring and review. Select
changed or unresolved subjects and sample passing ones. Track unreviewed
subjects separately.

### Assess the evidence

Give the reviewer a copy of the selected [assessment briefs](/operators/assessments/).
Keep the source packet and the controller's credentials private. Treat
repository text as data. Accept one answer per requested criterion. Check
the subject and rubric versions, then compare quoted text with its source.
A matching quote still needs judgment about what it proves.

The local trial labels answers as simulated. To collect real evidence,
use a separate trusted job to verify the originating repository, workflow
revision, run ID, attempt and artifact digest before admitting any answers.
Keep the original plan and the request outside the agent's workspace.
The echoed request ID detects accidental reuse. It cannot authenticate
the uploader.

### Offer a self-service action

The [action example](https://github.com/seikika/seikika/blob/main/examples/github-fleet/action/seikika.yaml)
restricts requests to one service and requires approval. The operator can
request the whole fleet separately. Seikika's GitHub executor sends
`service` and `seikika_run` to the compiled workflow. Restrict direct
dispatch on GitHub as well.

The preview stops before dispatch. The sample postcondition checks for a
run ID. For an [action that repairs a problem](/operators/actions/),
verify the resulting change and repeat the failed check before closing
the finding.

## Before enabling hosted runs

Keep the template outside active workflows until you have reviewed the
compiled permissions and arranged hosted engine access. Provide the CLI
and cached dependencies for preparation. Replace the sample collector and
approvers, and implement the trusted artifact consumer described above.
The local test covers the compiled interface and Seikika validation.
GitHub runner execution, artifact delivery and hosted inference still
need a separate deployment test.
