---
title: Infrastructure change and recovery
description: Use Seikika to review infrastructure changes, compare live configuration, and gate releases on observed evidence.
sidebar:
  label: Overview
  order: 1
---

Use the infrastructure package when you own a portal for cloud resources, Kubernetes workloads or managed hosts. It scores each stack in each environment. You can use the same scorecard for Terraform and Pulumi while keeping the native preview from each tool.

## Try the package

From the source checkout for infrastructure package 0.2.0, use a matching Seikika CLI and [runner connector](/connectors/runner/). Run the example on Linux from the checkout root.

```sh
seikika validate packages/infrastructure/tests
seikika test packages/infrastructure/tests
```

All 21 expectations should pass. For example, a stack whose cloud preview is missing can reach bronze if its release controls pass. The preview itself reads `unknown`.

## Connect your inventory

Include the package at a reviewed revision. Seikika runs the package's own adapter from the checkout root, so it needs `python3` on PATH and nothing copied. `inventory` and `receipts` are paths from the checkout root and default to `inventory.json` and `receipts.json`.

```yaml
include:
  - package: github:seikika/seikika/packages/infrastructure@<revision>
    with:
      minimum: silver
      inventory: inventory.json
      receipts: receipts.json
```

If your portal's `command` names `collect.py`, replace it with `inventory` and `receipts`; until you do, the package runs its own adapter with that command's arguments. Set `command` only to run a producer you own that prints the same stack records.

Put one entry per managed target in `inventory.json`. Give it a stable ID, title, owner, environment, target, framework, full source revision, boolean durability commitment and `policyRevision`. Use the immutable commit or digest of the effective resource policy and configuration. Put its observations in `receipts.json`. At observation time, record the ID, environment, target, revision, owner, durability commitment, framework and policy revision in the receipt. It carries a timestamp, a description of what was measured and the individual control results. The package README documents both JSON formats. Retain failed and unobserved targets in the inventory.

Run `seikika report .seikika` and open the **Infrastructure change and operation** scorecard. Confirm each enrolled target appears. Check a known failure against its native tool output. **Durable infrastructure recovery** applies to targets with a durability commitment. A missing or stale receipt leaves its measured controls unknown. Run a fresh observation when the policy or ownership changes. When upgrading from package 0.1, existing targets stay visible while their older receipts show unknown.

## Require the score in CI

Review the initial report and store its baseline on a protected ref. Require the job that runs the following command before merge. Its exit status blocks a regression or an unknown result. Protect the job definition and observation producer from changes by the candidate under review.

```sh
seikika report .seikika --baseline .seikika/results.json --ci --fail-on-unknown --verdict verdict.json
```

The job writes the machine-readable decision to `verdict.json`. A missing baseline blocks the decision. If validation reports an unknown new-entity floor, correct `minimum` before creating or updating the baseline. For baseline creation and package version management, see [Gate pull requests](/operators/ci/) and [Pin and install a package](/packages/#pin-and-install).
