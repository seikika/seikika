---
name: tools-coverage
description: Review a checkout or patch for missing standards evidence, find relevant tools for its files, and locate the source definition of a failing meta-standard. Use when planning standards work or reviewing an agent's changes.
---

# seikika tools coverage

1. From the Git checkout root, run discovery. For patch review pass the merge-base commit to `--changed-since`. Open the patterns and setup signals for a matching tool before proposing it.
   Inspect `fileTypes` even when a file has no recommended tools. On a PR run `seikika tools coverage --changed-since BASE --fail-on-new-type`. Exit 1 names newly introduced types awaiting a tooling review. Check the full report when auditing a language already present at the base. Record the applicable commands, scope, exceptions and open gaps in the policy’s `fileTypeReviews`.
2. Generate a full score report from the same working tree using the operator's normal connector selection. Pass it to coverage with the independent policy at `.seikika/coverage.json`, or select another policy with `--policy`. Keep report artifacts outside the checkout or in ignored paths.
3. In the JSON, inspect each file's observations. A missing subject needs a collector or policy investigation. Unknown rules need their input restored. A failing rule with complete evidence needs a standards or code review. Use the subject ID, owning file and JSON Pointer to edit or test the relevant definition.
4. To propose a new tool, run it with a small explicit rule set on the recommended paths and check a known violation. Record the pin, scope and findings. A reviewer decides whether to adopt it.

```sh
seikika tools coverage .
seikika report .seikika --skip runner,github-actions -o json --out /tmp/seikika-scores.json
seikika tools coverage --report /tmp/seikika-scores.json --path .seikika/standards/packages.yaml
seikika tools coverage --report /tmp/seikika-scores.json --fail-on-gap --format json
```

Exit 1 identifies incomplete enrolled subjects when requested. On error (exit 2), check the policy, portal and revision, then regenerate the full score report. Regenerate evidence after edits, including edits at the same Git revision. Review the coverage policy itself when a change reduces the denominator.

For a team's coverage through its chosen runner, use `seikika tools coverage runs` with same-revision check-run evidence. The tools-coverage-runs skill explains the per-team report.
