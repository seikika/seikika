---
id: D01M9KVXW5GKA4BDB8FN214KF5S
decided: 2026-12-12T00:54:56Z
---

# Keep workflow parsing out of checkout overview

## Decision Outcome

Checkout overview reports repository inventory, npm scripts, recognized
configuration paths and supplied check-run receipts. The v3 fields
`sourceReferences` and `sourceReferenceCount` describe parsed npm scripts.
Workflow analysis belongs to the GitHub-specific integrations.

## Decision Drivers

The previous overview parsed local GitHub Actions workflow files for literal
`run` and `uses` values. It treated the target of each `uses` as a source value.
Confident claims about an imported action or reusable workflow require its
resolved inputs, version and execution evidence.

## More Information

[Earlier overview decision](D01M9KDK9GQWFJD2ZPJMTZ349WS.md) ·
[Overview usage](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/tools-overview/SKILL.md) ·
[GitHub Actions package](../../packages/github-actions/README.md)
