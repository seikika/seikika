---
date: 2026-12-12
---

# Keep workflow parsing out of checkout overview

- The previous CLI sampler read `run` and `uses` values from local workflow
  YAML. It treated import targets as literal references. Checkout overview now
  uses its source sample only for npm scripts. The test fixture covers a direct
  step, local and remote reusable workflows, and malformed workflow YAML.
  [Decision](../decisions/D01M9KVXW5GKA4BDB8FN214KF5S.md) ·
  [Integration fixtures](../../crates/seikika-cli/tests/standards_coverage.rs)
- The three pinned benchmark checkouts still inventory 425 files and 23 package
  or workspace units. Overview v3 returned two npm scripts for p-limit and no
  source references for ripgrep or Click. All 126 focused CLI tests and
  all-target Clippy passed. [Overview](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/tools-overview/SKILL.md)
