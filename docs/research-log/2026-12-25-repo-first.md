---
date: 2026-12-25
---

# Check repository standards before release

This preflight covers the [adequacy portal](../../.seikika/adequacy/README.md).
It follows the [first review](2026-12-25-revisit-ci-adequacy-after-changes-to-tasks-and-scope.md).
It covers only the repository. Cloud and federated standards need separate trials.

These observations describe the [original branch](https://github.com/seikika/seikika/pull/826).
The study archive does not change the adoption baseline or replace any
practice reviews.

## Move the strict floor

We checked each of the five remaining scripts with strict TypeScript.
The language lint script had nine diagnostics and supplies the coverage check.
We typed its boundaries, awaited the lint report and checked the source path.
The captured language results matched byte for byte before and after the edit.
The adoption update at fc1ebc08 gained checked and types-clean for that file.
Strict checks now cover 10 of 14 modules. ESLint covers all 14.
Clippy covers 40 of 40 workspace crates under the default features.
Next try check-npm-release.mjs with 12 diagnostics. The other three had
18, 28 and 54. Review the effect on release checks before enrolling it.

## Check enforcement independently

On December 25 the GitHub rules API for main required merge-readiness.
The rule allowed an out-of-date branch. Check again at each release.
[Run 51714515110](https://github.com/seikika/seikika/actions/runs/51714515110)
passed the two Rust jobs and the final required check on the earlier PR.
[The portal job](https://github.com/seikika/seikika/actions/runs/51714515110/job/159866220709)
logged the script TypeScript project and ESLint with zero warnings at 03:22 UTC.
The saved adoption baseline matched at 03:24 UTC.
[The workspace job](https://github.com/seikika/seikika/actions/runs/51714515110/job/159866220729)
logged cargo clippy --all-targets --locked -- -D warnings at 03:22 UTC.
[Run 51708669660](https://github.com/seikika/seikika/actions/runs/51708669660)
also passed both steps and the final check.

We extracted the last jq expression from merge-readiness in ci.yml.
Set every dependency result to success with empty outputs. Vary one result
at a time for rust-self-portal and rust-workspace. For each job, jq accepted
success and rejected failure, cancellation and an unexpected skip.
These eight local controls test the predicate. Verify a hosted run on
the proposed revision before closing the three enforcement findings.
