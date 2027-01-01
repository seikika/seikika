---
title: Publish a standard
description: Package scorecards, test them with fixtures, and pin them in another portal.
sidebar:
  order: 1
---

Another team wants to adopt your check. What would they need to see before letting it block a pull request?

Put the rule, its configuration and its tests in a **standards package**. You publish the package. The operator of each portal decides where to apply it.

Give adopters a passing case, a failure they can reproduce and a repair they can try. Check the result on real software so they can judge whether the advice fits their project. [Project charter](/philosophy/)

## Start from an existing package

Use [the file-size package](/packages/file-size/) for a numeric rule or [the SARIF package](/packages/sarif/) to use findings from an existing tool. Browse all options in the [standards package directory](/packages/). To author a new data source, follow [Write a connector](/authors/connectors/).

A package typically includes these files:

| File | Purpose |
|---|---|
| `seikika-package.yaml` | Package name, version, parameters, and the fragments to include |
| `fragments/*.yaml` | Kinds, fields, connectors, or scorecards shared with a portal |
| `fixtures/` | Example records that exercise rules |
| `tests/*.test.yaml` | Expected outcomes over those fixtures |

If a threshold should move only in one direction, set its parameter's `tighten` value to `lower` or `higher`. For example, a lower failure-rate limit makes a rule stricter. Validation rejects a value that would loosen that limit.

From release 0.24, a package can say which releases it works with. Add `seikika: ">=0.25"` to `seikika-package.yaml` when it needs something that 0.24 lacks. Release 0.24 then refuses the package and names the range. Releases up to 0.23 ignore the key. To set an end too, write `">=0.25 <1.0"`. Always quote the value. `seikika validate` also warns about keys in that file that have no effect, such as a misspelled `tighten`.

## Choose when a standard applies

In a package fragment, put the `lifecycle` map on the scorecard or rubric you already ship. For example, use `lifecycle: {pre-edit: advisory, pre-pr: required, ci: required}` to show a requirement early and enforce it at review. Operators can use the same fields for portal-owned standards.

For a rubric, choose evidence fields that would actually change the answer to each question. Test the package in its fixture portal: save a passing assessment, change one evidence field, and run the plan again with `--fixtures`. Verify that only the dependent judgments become due and that the required stage exits 1. [Worked rubric and stage commands](/operators/assessments/#require-a-judgment-at-a-lifecycle-stage)

## Test the rules and the package

From the [Seikika source checkout](/start/install/#build-from-source), run:

```bash
seikika test packages/github-actions/tests
```

Look for passing expectations that cover both passing and failing rule outcomes. List each test file under `tests` in the test portal's manifest. If the command prints `0 passed, 0 failed`, no file is listed.

To test a connector's mapping, save its records as a fixture with the connector's name, such as `directory`:

```bash
mkdir -p portal/fixtures portal/tests
seikika connector records --name directory --portal portal \
  > portal/fixtures/directory.ndjson
```

Then assert on an entity in `portal/tests/teams.test.yaml`, and add `tests: [tests/teams.test.yaml]` to the manifest:

```yaml
name: teams
assert:
  - name: payments has a title
    expect: entity('team:payments').title == 'Payments'
```

A test or a rule reads an entity's fields, not its relations. To check a relation, also store it as a field, such as `parentId`.

Run `seikika validate` on a portal that includes your package to check its fragments and parameter values. If the rules need a tool, declare its version and run `seikika doctor` in the consuming portal.

## Share the package and pin it

Publish the package directory in a Git repository. In the consuming portal's manifest, add an entry like this one. Set the GitHub organization and repository to the repository you score.

```yaml
include:
  - package: github:seikika/seikika/packages/github-actions@0.22.0
    with: {githubOrg: acme, githubRepo: payments, failRateBronze: 15}
```

This package needs a workspace connector that reports `workflow` and `action-ref` records. Copy the connector configuration from the [package's test portal](https://github.com/seikika/seikika/blob/v0.22.0/packages/github-actions/tests/seikika.yaml) and install the binaries and tools named in the [package README](https://github.com/seikika/seikika/tree/main/packages/github-actions).

The include pins the package to a release. Seikika resolves a version such as `@0.22.0` to the Git tag `v0.22.0`, which must contain the package directory. To pin a commit instead, use its full SHA after the `@`. Use a relative path such as `../packages/github-actions` to work on a package in the same checkout. For consumers who can't read your repository, publish the package to a container registry instead. [Distribute packages through a container registry](/authors/registries/)

From the consuming portal directory, run:

```bash
seikika install .
seikika validate .
seikika doctor .
```

Commit `seikika.lock` with the manifest. The lock records the package content hash. On a clean CI runner, use `seikika install --frozen` to fill the cache from the committed lock. [Gate pull requests](/operators/ci/) describes how the report action uses the lock.

For the publishing checklist and release handoff, see [Package author development lifecycle](https://github.com/seikika/seikika/blob/main/docs/design/package-author-sdlc.md). Distribute a package through Git, a local path or a [container registry](/authors/registries/).

## When an adopter finds a defect

Before publishing a rule, run one real consumer operation that the rule is meant to protect. Keep that example alongside the passing and failing rule fixtures. A file-presence check can pass while the package manager still selects the wrong release.

When a team challenges your standard, reproduce its example on the assigned revision. Check which other consumers depend on the existing behavior. In the [two-mirror hearing](/philosophy/agent-trials/#when-two-teams-disagree-and-both-have-evidence), removing a yanked file worked for fresh builds and broke hash-pinned replay. The steward kept the accepted behavior for the first team and narrowed the requirement for the second.

Record your disposition and its reason on the originating case. For a correction, publish the successor and tell the affected adopter which revision to install and which consumer test to repeat. The adopter records verification after observing the remedy. [Review and verify a remedy](/operators/standards/#review-and-verify-a-remedy)

## Supply editing guidance with a package

To tie a procedure to the resolved scorecard, add `guidance` to that scorecard in the package fragment. Give it a stable `id` such as `file-size/within-limit`, a task `description`, and a package-relative Markdown `file`. For one section of a larger file, add `section` and mark the text with `<!-- seikika:guide SECTION -->` and `<!-- /seikika:guide SECTION -->`. Use the same section name in both markers. An optional `rubric` must refer to a rubric for the scorecard's entity kind.

Keep the procedure useful after vendoring. Reference a native check or fixture the adopter can run and name the evidence it establishes. Package guidance can explain a migration. The operator still chooses local parameters, exceptions, and gates. Verify the rendered reference, skill, and preflight entry in a consumer that uses different parameters from the package example. [Publish package-authored guidance](/operators/compiled-skills/#publish-guidance-carried-by-a-package)

Put a reviewed verification procedure beside the standard so operators can compile it against their local package parameters. Exercise a healthy consumer and a counterexample before distribution. [Author and operator walkthrough](/operators/compiled-skills/)

## List a first-party package

Name two decisions the package supports and the evidence a reader uses for each. Put both on the directory card and overview. Explain which connectors and native tools an operator supplies and which records or checks the package produces. Link a parameter reference generated from the shipped manifest.

Then choose one use for a page labeled **Worked example**. Run its fixture and capture the result a reader should see. The [publishing standard](https://github.com/seikika/seikika/blob/main/docs/design/package-field-guides.md) includes the review criteria. [Browse the package directory](/packages/)
