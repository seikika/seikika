# Does the fleet report cover every project the operator expects?

An operator who expected projects 101, 102 and 103 got a successful strict ratchet when 103 disappeared. The same two passing observations were correct after an approved transfer removed 103 from scope. Comparing project IDs with an independent roster distinguished the two cases. Both a small native Git/CI check and a check on Seikika's report made the right decision.

## Replay the decision

From the checkout root, use Python 3, jq and the CLI built from `e62749a5` or a compatible successor on PATH. The replay creates its output directory and preserves the source observations, roster, raw report, ratchet text and both decisions for every case.

```sh
d=experiments/gitlab-fleet-ci/coverage
python3 "$d/replay.py" --out /tmp/fleet-trial
diff "$d/results.json" /tmp/fleet-trial/results.json
```

| Input to the consumer | Baseline + strict unknown | Coverage check and native CI |
| --- | --- | --- |
| All three pass at the planned revision | Pass | Pass |
| 103 absent | Pass | Block, missing 103 |
| 103 explicitly unknown | Block | Block, unknown 103 |
| 103 passed at a previous commit | Pass | Block, stale 103 |
| Collection skipped | Pass | Block, skipped for all three |
| Approved, current exception for invalid 103 | Block | Allow, preserve the observed failure |
| The same exception expired or assigned to 101 | Block | Block, failed 103 |
| 103 absent while it has an exception | Pass | Block, missing 103 |
| 103 absent after approved transfer | Pass | Pass on the successor roster |
| 104 replaces 103 at the same count | Pass | Block, missing 103 and unexpected 104 |

The ordinary ratchet and the strict fleet gate answer different questions. The baseline records earlier scores. The operator supplies the population the audit promises to cover. Review the [case-by-case results](results.json), [native jq implementation](native.jq) and [report consumer](../../../examples/gitlab-fleet-ci/coverage.py).

In the live [GitLab acceptance](../../../examples/gitlab-fleet-ci/acceptance-gitlab.py), the provisioning account enrolled three projects. A separate read token reported two passing and one unknown after remediation. Archiving the empty project removed it from the audit. The same two-project report then blocked under the original roster and passed under the successor. The replay also requires both implementations to reject an empty scope, a missing exception decision and an impossible expiry date.

## Use the gate in an operator's CI job

Take stable project IDs and expected default-branch commits from the operator's provisioning or reviewed Git policy. Read the roster from a protected, approved revision selected outside the audit job. Retain the roster commit and trusted source instance with the receipt. Anyone who can shrink that roster or substitute the report can change the conclusion. The two roster files here model an original assignment and an approved transfer. Their presence in a checkout grants no authority at another site.

```sh
git show "${APPROVED_ROSTER_COMMIT}:${ROSTER_PATH}" > roster.json
seikika report examples/gitlab-fleet-ci -o web --out fleet-report &&
  python3 examples/gitlab-fleet-ci/coverage.py roster.json fleet-report/report.json > fleet-verdict.json
```

This example checks the `ci-config/valid-config` rule for one trusted GitLab instance. Pin the portal and gate code in CI. A null expected commit enrolls a project whose default branch is unavailable. A passing score needs a matching non-null revision. Stale here means a different commit. Evidence age would require collection timestamps and a separate policy. The calling job must supply `--skipped` when it skips collection. The script exits 0 for an allowed fleet, 1 for a blocked fleet and 2 for unreadable or incompatible input. Its JSON receipt records both input hashes. Store the original report with it.

An operator can use `allowInvalidUntil` in the protected roster for a named project's invalid configuration at one commit. Each entry names the revision, the reviewed decision and its last valid UTC date. The gate retains the raw failure and links the permission in its verdict. The example's fixture decisions model local authority. They do not exercise Seikika's journal or a real waiver approval.

For native CI, use the same approved roster and source observations. With the trial's omitted case the first command records each project's outcome and the second exits 1.

```sh
case_dir=/tmp/fleet-trial/omitted
jq -s -f "$d/native.jq" --slurpfile roster "$case_dir/roster.json" \
  --arg today "$(date -u +%F)" --argjson skipped false "$case_dir/observations.ndjson" > native.json &&
  jq -e 'all(.[]; . == "pass" or . == "excepted")' native.json
```

## Exchange scope with an OSCAL reader

The [assessment plan](plan.json) selects three inventory items by UUID. A fourth defined item, project 900, lies outside the selection. An independent jq implementation reads the selections and resolves each UUID to the namespaced GitLab ID. Compare those IDs with the report's score keys. The replay checks that the complete and omitted reports have respectively zero and one missing ID. This fixture exercises the scope selection from OSCAL 1.2.3. The illustrative SSP reference is outside the trial. The plan carries neither local enforcement nor Git revision freshness.

```sh
jq -f "$d/planned-projects.jq" "$d/plan.json"
```

## Hand off the next decision

A second operator supplies its own approved roster, existing CI job, one real scope change and the CI result from before adoption. Record which project or owner each workflow identified, whether either decision changed, and what review or setup it cost. Ask the operator whether to retain the native check, the Seikika report, both or neither. The fixture replay measures correctness. Its cases share one fleet and cannot establish independent adoption, relative cost or a reason to mandate a new default. [Hearing playbook](../../../docs/design/meta-standard-rebellion.md#run-a-hearing-from-challenge-to-adopter-verification) · [Independent adoption study](https://github.com/seikika/seikika/issues/258)

With a CLI that supports scorecard `expectedInventory`, add `--inventory` to the replay command. Each case also writes `inventory-verdict.json`. The replay takes the enrolled IDs from the independent OSCAL reader and switches to the approved successor roster after transfer. It checks missing IDs and CLI exit codes against the case oracle. The built-in comparison checks membership. The fleet-specific policy additionally checks commit freshness and time-limited exceptions.
