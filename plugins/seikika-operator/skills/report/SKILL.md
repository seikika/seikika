---
name: report
description: >-
  Scores a repository with its portal and prints every scorecard, including evidence for failing rules. Use when checking a repo portal, ratcheting against a committed baseline, or refreshing the published HTML report.
---

# seikika report

1. Skip connectors that need a network or a long run when the baseline was built that way.
2. Compare with --baseline. A new failure, larger evidence or a larger `measure` is a regression and the exit code is 1. A rule whose connector was skipped is `unknown` and is not a regression. An unknown whose connector ran still fails `--ci` and `--update`. A plain check passes it, so a gate that must not run without its tools (a kit's `optional: true` tool not installed) adds `--fail-on-unknown`.
3. Write the baseline with --update only after reading the diff. --ci fails when the file is stale. The ratchet verdict is the gate. The pages workflow generates the HTML and does not commit it.
4. Refresh the hosted page with `-o web --out DIR`. The page has Overview, Catalog, Campaigns and Scorecards; follow the `report-ux` skill when changing that UI, then judge it with `design-audit`.

```
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json
scripts/regen-site-report.sh
```

Use `--preview-update` with `--baseline` to inspect the exact proposed diff before running
`--update`. Regressions still fail and print their evidence. A rule with `findingIdentity: true`
compares evidence keys and their occurrence counts. Refresh the baseline on the default branch
when adding this policy to a rule. [Ratchet configuration](https://seikika.com/operators/ratchets/#compare-individual-findings)

**A health review is not the gate.** The gate skips `runner` and `github-actions` because their
results change with time and CI runs the tests itself. A review of a repository's health shouldn't
copy those flags. Keep `github-actions`: it reads the default branch's run history with
`GITHUB_TOKEN`, so a workflow stuck red on `main` (`main-not-stuck-red`), flaky jobs and slow
feedback are scored. Keep `runner` too, unless you ran the tests and lints yourself. The verdict
names each skipped connector with the rule outcomes it leaves unknown (`not checked: --skip …`).

```
GITHUB_TOKEN="${GITHUB_TOKEN:-$(gh auth token)}" seikika report .seikika -o md
```

In a pipeline, add `--verdict verdict.json`: it lists each regression as `{scorecard, entity, message, detail, causes}`, so the job can annotate or comment without parsing the text.

With --baseline (or --against) and neither `-o` nor `--out`, the output is the verdict alone, on stdout. New findings are listed once each, marked `+`, under the entity they are on, after the rules that report them (`no-high-findings, zizmor-clean: + high template-injection at line 40: …`). Findings already in the baseline are only counted ("and 9 finding(s) already in the baseline"). Fix the `+` items. Add `-o md` to see every scorecard as well.

Read the root cause under each `✗ worse` line before changing anything: the evidence, the `reproduce:` command (run it to see the finding with the tool alone), the quoted lines of the file the findings point at (edit those; the file doesn't need reading first), and for a repository level the scorecard that fell and the change that made it fall. Fix that change; don't update the baseline to hide it.

To work the failures, `-o failures` prints each one as JSON with its path, fields, measure, evidence, fix and the connector records it came from. `-o json` adds `campaigns`, and with --baseline each one's paydown since its recorded start. The default Markdown lists only entities with a failing or unknown rule; `--all` lists every one.

When you run the report more than once on the same checkout (the gate, then `-o md` or `-o failures`), add `--cache` to reuse each connector's result. Any edit Git can see runs them all again. Keep `--cache` out of CI. `--timings` shows which connector sets the wall time.

To see what one change did, use `--against <commit>` (for example `HEAD~1`, or a pull request's base). It scores the portal at that commit in a temporary worktree and compares, without a baseline file.

`-o standard` prints the portal's STANDARD.md from its manifest: rules, fixes, package parameters, campaigns, commands and a CI workflow. Regenerate it rather than editing it.

For an intended change to a standard (a lower limit, a wider pattern), use `--update --accept <scorecard>`. It records and lists that scorecard's regressions and restarts its campaigns, keeping each old start under `restartedFrom`. Regressions elsewhere still fail.

**Upgrading a pinned tool** (or adding one whose files already have findings): bump `version` under `tools:` and in the CI install step (`seikika tools config` prints installer input from the pin), run `seikika doctor`, then `seikika report … --baseline … --update --accept <that tool's scorecard> --keep-campaigns`. The new findings are recorded for that scorecard only, and its campaign keeps its start, so they show as the campaign going backwards. Without `--keep-campaigns` the campaign would restart at the new count.

Do not pass --update to hide a regression that has not been reviewed. If it fails, read the evidence first. A `WARN  WRONG` or `WARN  MISSING tool` line means a declared tool is off its pin or absent, and the regression line names it: fix the tool (`seikika doctor`) and rerun before trusting findings from connectors that run it.
`npm/site/.generated/report.json` is generated by the pages workflow and is not committed; preview it with
`scripts/regen-site-report.sh` so zizmor 1.32.0 and actionlint 1.7.12 match CI (a bare `-o web`
without those tools writes `unknown` for ci-lint rules).

When an adopter questions the rule itself, consult the `rebellion` skill and inspect `seikika rebellion assignments`. An explicit declaration records the defect and its scope while retaining the observed finding.

## Reuse verified measurements

With Seikika 0.13.0 or later, use `--observations PLAN --observation-state SCHEME:VALUE` only with a trusted portal and controller. Obtain the expected state independently. For a transfer, also supply `--observations-sha256 PIN` from a protected channel. Never authorize a plan with a digest from the same download.

Plan every selected user connector and explicitly skip reserved connectors. Keep the default `require-existing` to prevent a live measurement. Check the `reused` events, the expected subjects and the scores. Stop on exit 2, missing subjects or unknown required rules. A report can succeed with failed rules. Keep the existing gate during comparison. If results differ, quarantine the inputs and run the original command without observation options in a trusted checkout. See the [worked example](https://github.com/seikika/seikika/tree/main/examples/portable-observations).
