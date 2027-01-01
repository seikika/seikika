---
title: Semgrep standards
description: Turn Semgrep findings and inline suppressions into file-level scorecard results.
sidebar:
  label: Overview
  order: 1
---

Adding `nosemgrep` can silence a warning while the code stays the same. Run your existing Semgrep rules through this package to count findings and suppressions per file. Save a baseline to catch an increase in either count.

## Select a ruleset

You need the [published Seikika CLI](/start/install/), the [Runner connector](/connectors/runner/), a Semgrep binary, and a rule file or directory in your checkout. Replace the example path with the location of your rules and narrow `target` if needed. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/semgrep@v0.22.0
    with:
      config: .semgrep/rules
      target: src
```

The package accepts one config path and one target. Use the [SARIF package](/packages/sarif/) to run a Semgrep command with several separate config flags or targets. Set `countSuppressed: true` if you want the SARIF scorecard to count inline suppressions.

## Verify the findings

Run `seikika report .seikika -o failures` from the checkout root. Look for findings on the `semgrep` scorecard. A file without findings can disappear from the report when Semgrep emits no results for it.

If an expected finding is missing, run Semgrep with the configured rules and target. Check the rule's own path filters. Moving a rule file can change the finding names held by your baseline, so review that diff when moving rules. [Parameter reference](/packages/semgrep/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.22.0/packages/semgrep/tests)
