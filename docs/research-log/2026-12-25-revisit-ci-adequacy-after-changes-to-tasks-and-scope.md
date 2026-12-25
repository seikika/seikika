---
date: 2026-12-25
---

# Revisit CI adequacy after changes to tasks and scope

The [review procedure](../../.seikika/adequacy/README.md) now leaves a record for
the next maintainer. Each of the three practices had gold routing at `7b140594`.
I chose the script cohort first because the existing portal listed three files
while the directory contained fourteen eligible modules. I checked the other
practice, Clippy, against the root workspace.

| Local measurement | Before | After |
|---|---:|---:|
| Top-level script modules with effective ESLint rules | 3/14 | 14/14 |
| Modules checked in the strict TypeScript project | 2/14 | 6/14 |
| Workspace packages with clean default-feature Clippy results | 40/40 | 40/40 |

I ran the JavaScript adapter on all immediate `.mjs` and `.mts` scripts with the
original configs. I repeated the check with directory enrollment. Strict checks
exposed three unchecked lookups in the coupling test. The test now asserts each
result exists. The next three clean modules joined the strict project. Adding
`js-coverage.test.mjs` pulled in 26 diagnostics in `js-coverage.mjs`. Both remain
outside that project. Keep the type debt visible in the [baseline](../../.seikika/adoption/results.json).

An independent reader disputed a progression pass. With strict mode disabled,
a string initialized with undefined passed and still counted as checked.
The [consumer test](../../packages/task-runner/tests/test_review.py) now exercises
that case and a disabled strict-null override. The opt-in guard rejects both.
A separate run in a clean checkout produced fourteen ESLint outcomes. Removing
one outcome or marking it skipped in separate test copies made
`seikika tools coverage runs --fail-on-gap` reject each copy at 13/14.

The same consumer test scripts judgments to verify filing and closure. Editing
an unrelated note kept the assessment fresh. Changing the trigger and then the
guide made it stale each time. Two fresh passes closed two findings. Enforcement
remained uncertain. I replayed the final jq condition in the
[merge job](../../.github/workflows/ci.yml) with all other jobs successful.
Failure or an unexplained skip of either Rust job failed the condition.
This local replay cannot establish a hosted run or required branch rule.

## Challenge discovery

I reused the [field sample](../../experiments/task-field/REPLAY.md) without
executing project code. For each entry in [the roster](../../experiments/task-field/roster.json),
run `python3 -B packages/task-runner/review.py CHECKOUT --full`. Select the practice
by the suffix of the roster key. Count any CI or agent route separately from
local tasks. Compare with the two caller lists in the
[reference](../../experiments/task-field/runs/reference.json).

Across eighteen projects, seven of 22 active cases had a confirmed route in the
reader. Of the other fifteen, thirteen had a lexical lead. Four of six empty
cases also had leads. A lead merits inspection only. These observations
reuse known labels and cannot establish an accuracy gain on new projects.

The earlier local comparison supplied the same compatibility checks to both
delivery paths. Both accepted four clean final deliveries under the registered
criteria. A broader review found a Clippy issue in a test outside that policy.
The comparison held policy selection fixed. It cannot establish that assessments
improve selection or lower maintenance effort across handoffs.

## Rehearse release review

The current reader would reopen at least one review on 40 of the previous 100
first-parent changes. Thirty changes reopened all three practices. Only four
changed the route lists. A stable list can hide changes to commands, flags,
guides or policy. Inspect the diff before deferring a review.

To reproduce this estimate, start at `0d0077dc` and follow first parents in
chronological order through `7b140594`. Apply the current reader and the
[portal's watches](../../.seikika/adequacy/seikika.yaml) to each checkout.
Compare adjacent hashes and compare the full route lists separately. Keep
the reader fixed. Read old sources as data and never execute the old tasks.

Reviewing every change would request 100 practice reviews and 40 system
reviews. Group changed subjects once per interval ending at the three
release merges (`c9e0bbbb`, `6e69db01`, `6432b643`) and at the end.
That gives 12 practice and four system reviews before urgent exceptions.
These are counts of distinct subjects per interval. We still need measured
time, missed defects and delays before recommending a cadence elsewhere.

On 25 December the [active rules for main](https://api.github.com/repos/seikika/seikika/rules/branches/main)
required the merge-readiness status. This changes the evidence needed for
the three open enforcement questions. A hosted run on this revision remains
unverified. The separate legacy branch protection endpoint returned HTTP 403.

## Exercise a suppressed defect

In a scratch copy of `25a49701`, I appended an unused string initialized with
undefined to the checked browser-waits test. ESLint and TypeScript failed.
With a file-wide ESLint disable and a TypeScript ignore, both tools exited
zero and the adapter reported two clean results.

I repeated the experiment with the new lint config. ESLint failed on the
ignored directive and unused variable. TypeScript still reported clean.
The adapter recorded the lint failure. A valid export and an intentional
negative test with a described expected error both passed. Review the
description and scope of an exception separately. The [regression test](../../packages/task-runner/tests/test_review.py)
includes JavaScript and TypeScript cases. This policy belongs to the
maintainer checkout. Other consumers supply their own config.

## Follow the next finding through the ratchet

Strict checking now covers 9/14 modules, up from 6/14 in the first pass.
The [coverage reader](../../scripts/js-coverage.mjs) and its test entered the
project after 26 diagnostics. I annotated the inputs, arrays and map with
JSDoc and gave the previous line number a numeric initializer. The coverage
command emitted byte-identical records. In a separate copy, assigning a string
to the covered line count failed with TS2322. A rest parameter annotation
also brought the npm release selection test into scope. Five modules remain.
Inspect the language lint script next. Its output feeds the coverage check.

Before updating the adoption baseline, the check reported exactly six gains
across three files and refused the stale baseline. No rule regressed.
The compiler project edit reopened the type and system reviews. Updating
the shared baseline also reopened lint and Clippy. These extra reviews are
a cost. Before narrowing a watch, verify that an independent regression in
each practice still reopens its review.

I repeated the receipt test on the second iteration. For each of the 14
script outcomes I removed it in one copy and marked it skipped in another.
All 28 copies failed and named the missing path. Reversing the complete list
passed. Duplicate paths, another revision and an invented path failed.
