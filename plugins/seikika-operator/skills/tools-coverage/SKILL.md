---
name: tools-coverage
description: Review a checkout or patch for missing standards evidence and locate the source definition of a failing meta-standard. Use when planning standards work or reviewing an agent's changes.
---

# seikika tools coverage

Start a repository inventory with `seikika tools overview CHECKOUT...`. It works
on read-only Git checkouts and accepts multiple roots in one call. The
tools-overview skill covers language shares and source-linked evidence. Use
`seikika tools coverage` for detailed file-by-file and enrolled policy review.

1. Run coverage from the Git checkout root. For a PR, pass the merge base to `--changed-since` and use `--fail-on-new-type` to detect file types awaiting a tooling review. Exit 1 identifies a missing review. Inspect `fileTypes` in the JSON for the paths and recorded decisions. Record the chosen commands, scope and exceptions in the policy's `fileTypeReviews`.
2. Generate a full score report from the same working tree using the operator's normal connector selection. Pass it to coverage with the independent policy at `.seikika/coverage.json`, or select another policy with `--policy`. Keep report artifacts outside the checkout or in ignored paths.
3. In the JSON, inspect each file's observations. A missing subject needs a collector or policy investigation. Unknown rules need their input restored. A failing rule with complete evidence needs a standards or code review. Use the subject ID, owning file and JSON Pointer to edit or test the relevant definition.

```sh
seikika tools coverage .
seikika report .seikika --skip runner,github-actions -o json --out /tmp/seikika-scores.json
seikika tools coverage --report /tmp/seikika-scores.json --path .seikika/standards/packages.yaml
seikika tools coverage --report /tmp/seikika-scores.json --fail-on-gap --format json
```

Exit 1 identifies incomplete enrolled subjects when requested. On error (exit 2), check the policy, portal and revision, then regenerate the full score report. Regenerate evidence after edits, including edits at the same Git revision. Review the coverage policy itself when a change reduces the denominator.

For a team's coverage through its chosen runner, use `seikika tools coverage runs` with same-revision check-run evidence. The tools-coverage-runs skill explains the per-team report.
