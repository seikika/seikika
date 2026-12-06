---
date: 2026-11-20
commit: e2f4b16d63
---

# Report GitHub Action

**Context:** D69

`actions/report/action.yml` validates against SchemaStore's `github-action.json`, and `.github/workflows/ci.yml` against `github-workflow.json` (0 errors, after restoring the `on` key PyYAML reads as `true`). actionlint could not be installed in this session (blocked), so the workflow is not linted beyond the schema. `run.sh` run locally against a pilot repository made from the starter, through every result: `missing-baseline` (exit 1), `update` creating `results.json`, `pass`, `regressed` (deleting CODEOWNERS: 3 rules now fail), `stale` (adding a LICENSE: improvement not recorded), `check` passing the same stale state, an unknown mode and a missing portal (`error`, exit 2), with a relative `seikika-dir` and a `working-directory`. A first classifier matched "no regressions" as a regression; fixed by matching the verdict phrase. The build-from-source path and the uploaded artifacts are exercised only in CI (`report-action` job), not yet observed on GitHub. Starter portal: `seikika test` 5/5; on this repository it reports no CODEOWNERS and no LICENSE (licence Q1). `seikika validate` accepted a CEL call to an undeclared function (`flatten`) that failed only at derive time: more evidence for Q10
