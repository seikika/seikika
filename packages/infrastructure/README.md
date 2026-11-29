# Infrastructure quality

Use this package to see which infrastructure changes are ready for release and which deployed resources need attention. Its two scorecards turn tool observations into catalog entries, findings and CI decisions. Terraform, Pulumi, GitLab and other evidence producers keep their own configuration and execution paths.

Enroll a stable stack ID once for each environment and target. Give the inventory an operational owner and a revision supplied by the trusted release system. Keep the inventory outside the control of an unreviewed candidate. Record missing receipts against existing inventory entries. Protect inventory removals and scope changes in code review. This package cannot discover an omitted account.

## Install

Vendor this directory under `.seikika/package` or include the package at a reviewed immutable Git revision using your normal Seikika distribution workflow. When using the bundled Python adapter, vendor `collect.py` at the command path too. The command runs relative to the directory where the portal process starts. Run from the consumer checkout root.

```yaml
include:
  - package: ./package
    with:
      owner: group:platform
      minimum: silver
      command: [python3, .seikika/package/collect.py, inventory.json, receipts.json]
```

After publishing a reviewed package revision, use `github:OWNER/REPO/packages/infrastructure@COMMIT_SHA` as the package source, run `seikika install`, commit the resulting `seikika.lock`, and use `seikika install --frozen` on CI. The local include above works directly from the supplied archive.

The standard steward owns the scorecards. The stack owner handles findings. Choose bronze, silver or gold as the floor for new stacks following an adoption audit. Bronze requires an identified, controlled release. Silver also requires preview and policy. Gold adds an observed configuration comparison. The separate recovery scorecard applies to stacks declared durable.

### Upgrading from 0.1

Version 0.2.0 binds observations to the effective resource policy, owner, durability commitment and framework. Put the immutable commit or artifact digest of the effective policy in `policyRevision`. Include policy configuration and data that influence the decision in that revision. The observer records the scope it actually evaluated when it runs. Distribute the updated adapter and scorecards together, then re-observe each enrolled target. Existing inventory entries stay visible while older receipts show unknown. Renaming a display title or changing a link preserves the evidence.

Use a CLI built from the accompanying source revision for misspelled-floor validation. From the unpacked package directory, `python3 -m unittest discover -s tests` checks your installed CLI and runner against a real baseline, including this configuration error.

## Evidence

Both adapter inputs are JSON arrays keyed by `id`. Here is an inventory entry.

```json
{"id":"west-archive","title":"West archive","owner":"group:records","environment":"prod","target":"aws/123/us-west-2/archive","framework":"OpenTofu","revision":"63b415e1447ef7d69491f3cb71fbef9bf9f14662","durable":true,"policyRevision":"696be012f038ecc4e8897c3ff89ce9b29ae9c472"}
```

A receipt repeats the ID, environment, target, source revision, owner, durability commitment, framework and policy revision, adds a timezone-qualified `observedAt`, a human-readable `detail`, and a `controls` object. The supported keys are `release`, `preview`, `policy`, `drift` and `recovery`. Each measured control has a boolean `passed` and a short `detail` identifying its evidence. For example, a drift detail can read “GetBucketVersioning returned Suspended for west-archive, desired Enabled, job 127.” For multi-resource checks supply a stable string array named `findings` on the result. Include every failing resource and rule ID so the ratchet can detect additional violations. A scalar summary tracks only the control outcome. Omit an unobserved control and explain the coverage in the receipt detail. The default observation lifetime is 86,400 seconds. Override `--max-age` in the command to suit your operational interval.

The adapter rejects duplicate identities, empty inventories, malformed control results and unexpected receipt IDs. A missing, expired, future or mismatched observation leaves the inventory visible with unknown outcomes. Time and revision binding depend on the trusted observer. Use a full Git commit SHA or SHA-256 artifact digest. Restrict receipt writers, protect the policy and pin the release under test. Export brief findings only. Keep raw templates with secrets, diffs, state, plan files and credentials in restricted artifact storage.

Other producers can emit the same runner NDJSON interface directly. Each record has `type: record`, `kind: stack`, `externalId: stack:<id>`, and `data` containing the inventory fields, observation time, detail and measured controls. The producer then owns completeness, scope binding and freshness. Run the adapter alone to inspect its output.

## Use the result

```sh
seikika validate .seikika
seikika report .seikika -o web --out public
seikika report .seikika --baseline .seikika/results.json --update
seikika report .seikika --baseline .seikika/results.json --ci --fail-on-unknown --verdict verdict.json
```

Create the baseline after reviewing the first report. Run the last command as a required job and retain its verdict on failure. The report command without a baseline produces a report even when controls fail. Review audited improvements before updating the baseline. Never recreate the baseline in a candidate's required job. A strict gate rejects missing observations. A skipped recovery scorecard means that the inventory declares an ephemeral target.

The optional [OPA destructive-change policy](examples/destructive-change/protect.rego) consumes a native Terraform or OpenTofu JSON plan and a trusted list of protected resource addresses for the target. Evaluate `data.infrastructure.change.allow` before applying the saved plan. OPA returns false for missing protection data, malformed change entries and incomplete plans. A protected deletion or replacement also returns the matching address in `data.infrastructure.change.findings`. An explicitly empty protection list is valid for a target whose policy protects no addresses. Run its tests with `opa test packages/infrastructure/examples/destructive-change`.

The package ships with passing, failing, missing and out-of-scope cases. From this source checkout run `seikika validate packages/infrastructure/tests` and `seikika test packages/infrastructure/tests`. The [research](../../docs/infrastructure-as-code-research.md) gives the rationale and source comparisons. The [GitLab integration](../../examples/infrastructure/README.md) exercises actual tools and disposable target APIs.
