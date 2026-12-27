---
id: D01M9616437CTVT76DEVSKSVGVW
decided: 2026-12-06T15:57:27Z
---

# Code review checklists are compiled from the standards, and shell scripts get one

## Decision Outcome

**Open Code Review (OCR) reviews against the same scorecard and rubric that CI and agents use.**
Each review checklist is compiled from those sources, so it cannot drift from them. Shell
scripts are the first domain to get a checklist. Their tool-decided rules also run in the fast
local loop. The OCR internals behind this decision are recorded in
[the research log](../research-log/2026-12-06-open-code-review-rules-and-prompts.md).

1. **`seikika skills compile RECIPE --format review-rule`** renders a recipe as a reviewer's
   checklist. It installs as `NAME.md`, and `--check` detects drift as it does for a skill. The
   checklist has three parts:
   - the scorecard's rules, under a heading that tells the reviewer tools enforce them and not to
     comment on them;
   - each rubric criterion with its question, guidance and its passing and failing examples;
   - the guide sections the recipe names.

   OCR inserts the file under "Review Checklist" in its prompt. That slot is the only part of the
   prompt a project can change.
2. **The checkout's `.opencodereview/rule.json`** points shell paths, including the extensionless
   MCP launcher, at `.opencodereview/rules/edit-seikika-shell.md`. It does not set
   `merge_system_rule`, because OCR's generic checklist for `.sh` files asks about SQL injection and
   XSS. It sets `include: ["**/*.bats"]`, because OCR otherwise skips the Bats suite as an
   unsupported extension. `scripts/check-generated.sh` fails when the checklist is stale.
3. **The shell package ships a review rubric, `<name>-review`,** with five criteria:
   failure-handling, guarded-side-effects, documented-contract, behaviour-tested and
   justified-suppressions. Each has examples. Each `ShellScript` record carries a content hash
   (`hash`), so an assessment goes stale when the file changes. No scorecard requires an
   assessment yet. The rubric is guidance for reviewers and agents, through the compiled
   `edit-seikika-shell` skill and the OCR checklist.
4. **`mise run check:shell` runs ShellCheck and shfmt over the Bats suite and every maintained
   script.** `scripts/check-shell.py` lists the files with `git ls-files` and the pathspecs of the
   `maintainer-shell` include, so the fast loop checks what the ratchet scores. ShellCheck's
   SC2314 flags a bare `!` in a Bats test that can never fail the test, so a tool catches it
   before review.

## Pros and Cons of the Options

Rejected:
- **Merging with OCR's system rule.** The generic checklist spends the reviewer's attention on
  web vulnerabilities that do not apply to shell scripts, and OCR has no shell checklist to merge.
- **A custom lint for a bare `!` in Bats.** ShellCheck already has SC2314. The gap was only that
  the fast loop did not run ShellCheck on `.bats` files.
- **Requiring a recorded assessment per script now.** The rubric starts as guidance. A scorecard
  rule can require assessments once the criteria have produced verdicts worth keeping.
- **Including `**/tests/**/*.rs` in OCR's review.** That belongs to a Rust review checklist,
  which is out of scope here. OCR's default exclusion still applies to Rust tests.
