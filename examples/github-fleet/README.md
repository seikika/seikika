# Review governance, CI and recovery across a GitHub fleet

Payments passed CI and restored every byte in the drill. Its test still missed
the duplicate charge that prompted the review. Run this example to see how a
platform team can find that gap while keeping the measurements independent of
the reviewer.

The [GitHub Agentic Workflow](workflows/fleet-review.md) uses
[DeterministicOps](https://github.github.com/gh-aw/patterns/deterministic-ops/).
A local rehearsal runs its preparation step and substitutes saved answers for
the agent. It uses the Seikika CLI, synthetic records and a private scratch
portal. It needs no GitHub runner, API key, model call or database.

## Check interoperability locally

Start at the Seikika checkout root on Linux with Bash, jq, GNU coreutils,
Seikika CLI 0.22.0 on PATH and the repository Rust toolchain. Use a checkout
that includes [governance.sql](governance.sql). Cargo needs
cached dependencies. If necessary, run `cargo fetch --locked` once during
setup. The example uses Cargo offline.

With GitHub Agentic Workflows CLI v1.4.8 installed, run the
[interoperability test](interop.sh).

```bash
bash examples/github-fleet/interop.sh
```

Expect one fresh assessment for Orders and three for the operator batch.
The script prints the private output directory. Inspect `compile.log` for
compiler warnings and `orders/fleet/check.json` for the accepted assessment.

| Handoff | What the test checks |
| --- | --- |
| SQL → Seikika | The controller replays the capture with zero HTTP reads. It checks every subject and revision and compares all governance scores with the SQL outcomes. |
| Seikika → Actions | The compiled workflow filename, required inputs, choices and run name match the self-service action. Renaming the request ID breaks the test. |
| Actions → reviewer | The test takes the service from the Seikika preview and runs the compiled preparation commands with a private staging directory. The reviewer receives the selected briefs byte for byte. |
| Reviewer → Seikika | Both compiled artifact configurations allow one `responses.json` up to 65,536 bytes. A saved answer stands in for the model and upload. Seikika checks the original observation plan and assessment freshness. An earlier response or a fleet response to a single request is rejected. |

The harness checks the exact preparation script before executing it. If
compilation changes the script or artifact settings, inspect the generated
lock and compare it with `verify_lock` in the [controller](../../crates/seikika-model/examples/github_fleet.rs).
The [GitHub executor tests](../../crates/seikika-exec/src/ci/github.rs) exercise
dispatch and tracking separately against a loopback HTTP server.

```bash
cargo test --offline --locked -p seikika-exec --lib ci::github::tests
```

Hosted execution is still unverified. A deployment needs to preserve the
controller's original private plan across jobs and associate the returned
artifact with the expected run and attempt before running the validator.
The example stops at a candidate upload. No workflow imports it automatically.

## Run the three-service case

To exercise the Seikika side without installing the workflow compiler, run
the fixture rehearsal from the checkout root.

```bash
work=$(mktemp -d)
bash examples/github-fleet/run.sh demo "$work/demo"
jq '.campaigns["release-checks"].entities' "$work/demo/report.json"
cat "$work/demo/portal/assessments/response/service/payments.yaml"
```

The campaign has three services. Only Payments meets the mechanical target.
The release engineering team owns the three rules and the review procedure
through `group:platform` in the [portal](seikika.yaml).

### Check repository governance

The [SQL standard](governance.sql) checks for a named owner, at least
one required approval and mandatory CI. The reviewer asks whether the
policy requires a second person from the owning team. Compare the two
results before deciding what to fix.

| Service | Measured controls | Independent owner approval |
| --- | --- | --- |
| Payments | Pass. The ledger team owns the code, CI is mandatory and one approval is required. | Fail. Any contributor can approve. Require the ledger team on ledger changes. |
| Orders | Fail. CI is optional. Add the required check. | Pass. An inventory team member other than the author must approve reservation changes. |
| Archive | Unknown. The roster includes Archive but the collector supplied no controls. | Unsure. Collect the approval policy and verify who owns the code. |

Run this in the same shell to replay the standard independently. A standard
returns 1 for this mixed result. Inspect the rows and the completeness flag
before treating that status as a finding. Exit 2 means the query or input
failed. Recollect from a trusted source if a capture fails verification.

```bash
capture="$work/demo/capture.json"
status=0
seikika sql --budget 0 --metrics --replay "$capture" > "$work/replay.json" || status=$?
test "$status" = 1
jq -e '.offline and .http_reads == 0 and .incomplete == false' "$work/replay.json"
jq '.rows[] | {subject, outcome, owner_team, approvals, requires_ci}' "$work/replay.json"
```

The [roster source](roster-source.json) and [control source](controls-source.json)
run fixed local commands to read [expected repositories](roster.json) and
[observations](controls.json). The join keeps missing observations visible.
An extra or stale observation has no matching subject. A duplicate creates
two rows for one subject. The standard rejects both cases. A known violation
fails the check even if another setting is missing.

A blank team name fails the ownership requirement, including a name made
entirely of whitespace. An unobserved team leaves the control unknown.
In either case the controller accepts only `unsure` for the ownership
question. A policy can name a reviewer without establishing who owns the
code. Collect the owning team independently before repeating the review.

For a pilot, replace these commands with trusted read-only exports.
The HTTP budget covers Seikika's own requests. An external command needs
its own access limits. Verify effective rulesets, required checks and team
identity separately. A CODEOWNERS file alone cannot establish enforcement.
See the [SQL source contract](../../crates/seikika-cli/README.md) and
[rollout checks](../../docs/design/sql-readiness.md).

### Compare CI and recovery with the review

| Service | CI for the selected commit | Restored bytes | Does the test reproduce the incident? | Is cutover safe to follow? |
| --- | --- | --- | --- | --- |
| Payments | Pass | Pass | Fail. One charge and HTTP 201 miss a retry after timeout. | Pass. Compare totals and keep the old primary on mismatch. |
| Orders | Fail | Fail | Pass. Two requests race for one unit and assert one winner. | Fail. The operator switches on job exit even when the data differs. |
| Archive | Unknown | Unknown | Unsure. Collect the test at this revision. | Unsure. Collect the missing runbook. |

**CI and incident coverage.** The controller compares the run head to the
planned revision. Only a matching success or failure decides the rule.
Archive's green run belongs to another commit. For Orders the test describes
the right scenario, but a failed run still requires investigation. For
Payments add a lost-response test that retries the charge and checks the
ledger for exactly one debit. Once that test runs reliably, record its result
as a check and narrow the review question.

**Restore and cutover.** Compare the original and restored UTF-8 bytes before
asking about the instructions. Orders restored `units=0` from `units=1`.
Keep traffic on the old primary, fix the restore and repeat the comparison.
A matching sample establishes nothing about other rows or recovery time.
The review checks whether an operator knows when to stop.

## Inspect the evidence

1. The [controller](../../crates/seikika-model/examples/github_fleet.rs)
   matches the [operator roster](roster.json) to [captured examples](snapshots.json).
   A duplicate, extra, wrong revision or missing row stops the batch. An
   explicit missing measurement keeps its service visible as unknown.
2. The controller writes one observation packet and a plan under `export/`.
   The roster digest identifies the intended snapshot. The packet records
   the digest of `export/inputs.json`, collector source digest, attempt and
   simulated observation time. The input list pins the snapshot file, SQL
   capture and replay. Only this rehearsal assigns the current clock to fixtures.
   SQL captures include complete input tables. Keep them in the private
   directory. Replay checks consistency. Authenticate the producer separately.
3. `seikika report --collection require-existing` and
   `seikika assess check --queue --with-briefs` replay the same pinned plan.
   Compare `before.json` and `after.json` with the observation traces in
   `check.json`. The full queue includes Payments. Filtering to campaign gaps
   here would hide the passing service that most needs review.
4. The controller sends only selected briefs to the reviewer. It checks the
   subject and rubric hashes, the exact set of answers and a verbatim excerpt
   for each decisive verdict. It supplies the file path, identity and time.
   Seikika validates the candidate files in a separate directory. Only
   a complete, fresh batch enters the scratch portal. A modified packet
   leaves the portal unchanged. All three valid fixture assessments are fresh.
   Two fail and one remains unsure. A real quote can still support a bad
   conclusion, so keep these judgments advisory.

For this small portal, the outcome assertions in [run.sh](run.sh) and the
adverse tests below exercise the rules directly. For operator adoption,
[review the standards themselves](../../packages/meta-scoring/README.md)
and have owners challenge the judgments before enabling gates.

## Try a local reviewer

Use the same shell as the three-service case. This selects Orders and tests
the handoff with one saved response. Only the fixture producer wraps the
saved answers. For a manual trial, have the reviewer supply the entire
response, including the request ID.

```bash
sample=examples/github-fleet
bash "$sample/run.sh" prepare "$work/orders" orders
jq --slurpfile briefs "$work/orders/review.json" '
  {requestId:$briefs[0][0].requestId, answers:map(select(.entity == "service:orders"))}
' "$sample/responses.json" > "$work/answer.json"
bash "$sample/run.sh" trial "$work/orders" "$work/answer.json"
```

Orders should be fresh and fail cutover. The other services remain missing.
A trial accepts one batch per preparation. To repeat, use a new directory.
Always name a service when preparing a request. Only use `prepare DIR all`
for an operator batch. To check missing scope, oversized answers and repeat
submissions locally, run `bats examples/github-fleet/requests.bats` with Bats 1.12.0.
The packet expires after one hour. If it expires, prepare a new snapshot.
Each preparation derives a request ID from the plan digest, selected service
and available Seikika and GitHub run and attempt IDs. An unchanged subject
can still belong to a different request. The ID detects accidental replay.
Authenticate the artifact and its origin separately before trusting an answer.

To try Claude Code or Codex interactively, give a signed-in session a copy
of `review.json` and the instructions below the workflow frontmatter. Ask
it to read that local copy and save the JSON answer in place of the sample
answer above. Keep the private controller directory outside its workspace.
Skip the artifact upload. Use only synthetic or approved excerpts. The trial
labels every answer as simulated, including manually supplied answers.
Never publish these files as evidence about a real service.

## Check coverage at scale

```bash
bash examples/github-fleet/run.sh scale "$work/scale"
wc -l "$work/scale/batches.ndjson"
cargo test --offline --locked -p seikika-model --example github_fleet
```

The generator repeats the three cases under 1,000 aliases. Each rule should
show 334 passes, 333 failures and 333 unknowns. The script reconciles 50
batches of 20 briefs against the roster. It makes no judgments in this mode.
This exercises local admission, scoring and batching. GitHub collection
rates, model quality and runner capacity remain unmeasured.

For a pilot, take an independent inventory from provisioning and resolve
stable repository IDs, owners and commit SHAs. Use a trusted read-only
collector to fetch the required workflow ID, event, head, attempt, conclusion
and source links. Authenticate the restore job and its exported comparison.
Never execute code from a target repository in the collector. Preserve
collection errors and the original observation times.

Shard by stable ID and limit concurrency per installation. Retry throttled
requests with backoff. Keep an explicit list of uncovered targets if a
shard stops. Reconcile before reporting a fleet percentage. Send changed
and unresolved subjects first, plus a sample of green services. Count
unreviewed subjects separately. Retain the authorized plan pin outside the
artifact store and bind accepted answers to the full input and policy
digests, reviewer, workflow revision and run. A 12-character subject hash
alone cannot authenticate a producer. See the
[assessment design](../../docs/design/decision-assessors.md).

## Preview a self-service request

```bash
jq '{inputs, approval, effects}' "$work/demo/preview.json"
jq .errors "$work/demo/refused.json"
```

The demo uses `seikika sql --from` to select the only failed governance
result from the captured rows. It stops if there is no single failure.
It passes that service to `seikika sql --preview-action request-review`
on the fixture portal. The [action](action/seikika.yaml) allows one service.
The preview requires
approval from Ann or Bob and targets `fleet-review.lock.yml` on `main` in
a placeholder repository. It rejects `all`. The workflow also supports
operator batches. Restrict direct dispatch separately before deployment.
The rehearsal stops at preview.

Seikika's [GitHub executor](../../crates/seikika-exec/src/ci/github.rs)
sends the service and `seikika_run`. This action requests a workflow run.
Its postcondition checks for a returned run ID. It cannot establish that
the agent supplied valid evidence or that a defect was fixed. For a repair
action, have the owning portal approve a proposal, verify the merged
revision and rerun the failed rule before closing the finding. See
[federated actions](../../docs/design/federated-actions.md).

## Compile without dispatch

With the GitHub Agentic Workflows CLI v1.4.8, compile in a scratch directory
to keep the generated lock outside the active workflows. The SHA pins the
matching [action release](https://github.com/github/gh-aw-actions/commit/77d9990c6365a3aec005be071518ac236abafce5).

```bash
mkdir "$work/compiler"
cp examples/github-fleet/workflows/fleet-review.md "$work/compiler/"
(cd "$work/compiler" && gh aw compile --no-check-update --action-mode action \
  --action-tag 77d9990c6365a3aec005be071518ac236abafce5 fleet-review.md)
```

Expect a lock file. A fresh compile can flag the hosted Codex engine's
credential references and an unverified engine release age when offline.
Leave the workflow inactive. Local subscriptions do not supply those hosted
credentials. Any future deployment also needs a trusted toolchain and CLI,
a protected controller outside the agent job and an independent consumer
for the candidate artifact. The workflow limits uploads to one small
`responses.json` file. It has no authority to change the portal.
