---
title: Infrastructure change and recovery
description: Use Seikika to review infrastructure changes, compare live configuration, and gate releases on observed evidence.
sidebar:
  label: Overview
  order: 1
---

Use the infrastructure package when you own a portal for cloud resources, Kubernetes workloads or managed hosts. It scores each stack in each environment. You can use the same scorecard for Terraform and Pulumi while keeping the native preview from each tool.

## Try the package

[Install Seikika 0.16.0](/start/versions/#build-a-tagged-example) and the [runner connector](/connectors/runner/). On Linux, run these commands from the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0).

```sh
seikika validate packages/infrastructure/tests
seikika test packages/infrastructure/tests
```

The test prints `21 passed, 0 failed`. For example, a stack whose cloud preview is missing can reach bronze if its release controls pass. The preview itself reads `unknown`.

## Connect your inventory

Include the package from the v0.16.0 release. Seikika runs the package's own adapter from the checkout root, so you don't copy any files. The adapter needs `python3` on PATH. `inventory` and `receipts` are paths from the checkout root and default to `inventory.json` and `receipts.json`.

```yaml
include:
  - package: github:seikika/seikika/packages/infrastructure@v0.16.0
    with:
      minimum: silver
      inventory: inventory.json
      receipts: receipts.json
```

If your portal sets a `command` that runs `collect.py`, replace it with the `inventory` and `receipts` parameters. Until you do, the package runs its own adapter with that command's arguments. Set `command` only to run a producer of your own that prints the same stack records.

Put one entry per managed target in `inventory.json`. Give it a stable ID, title, owner, environment, target, framework, full source revision, boolean durability commitment and `policyRevision`. Use the immutable commit or digest of the effective resource policy and configuration. Put its observations in `receipts.json`. At observation time, record the ID, environment, target, revision, owner, durability commitment, framework and policy revision in the receipt. Each receipt also carries a timestamp, a description of what was measured and the individual control results. The package README documents both JSON formats. Retain failed and unobserved targets in the inventory.

Run `seikika report .seikika` and open the **Infrastructure change and operation** scorecard. Confirm each enrolled target appears. Check a known failure against its native tool output. **Durable infrastructure recovery** applies to targets with a durability commitment. A missing or stale receipt leaves its measured controls unknown. Run a fresh observation when the policy or ownership changes. If you upgrade from infrastructure package 0.1, which had no `policyRevision`, existing targets stay visible and their older receipts show unknown.

## Require the score in CI

Review the initial report and store its baseline on a protected ref. Require the job that runs the following command before merge. The command exits with status 1 on a regression or an unknown result, which blocks the merge. Make sure the pull request under review cannot change the job definition or the observation producer.

```sh
seikika report .seikika \
  --baseline .seikika/results.json \
  --ci \
  --fail-on-unknown \
  --verdict verdict.json
```

The job writes the machine-readable decision to `verdict.json`. If the baseline file is missing, the command exits with status 1. If validation reports an unknown new-entity floor, correct `minimum` before creating or updating the baseline. For baseline creation and package version management, see [Gate pull requests](/operators/ci/) and [Pin and install a package](/packages/#pin-and-install).
