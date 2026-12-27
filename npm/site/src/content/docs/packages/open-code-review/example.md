---
title: Worked example — Find the languages an AI reviewer misses
description: "A maintainer wants to know which code Open Code Review would review against a checklist for its language before trusting its approvals."
sidebar:
  label: Worked example
  order: 3
---

A maintainer wants to know which code Open Code Review reviews against a checklist for its language before trusting its approvals. The test portal replays recorded OCR and tokei records for a small repository in Rust, Python, Vue, Go, shell and CUE.

## Replay the fixture

[Install Seikika 0.19.0](/start/versions/#build-a-tagged-example) and run these commands from the root of a clone of the [v0.19.0 source](https://github.com/seikika/seikika/tree/v0.19.0). The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/open-code-review/tests
seikika report packages/open-code-review/tests --fixtures -o html --out report.html
```

Check that the test for excluded Rust files passes.

## Inspect the result

Open the generated report in a browser and find `language:rust` in the catalog. It fails **Test files are reviewed** with `*.rs (such as tests/api.rs)` as evidence, because OCR's default exclusions skip `**/tests/**/*.rs`. Its merged project rule passes **Project rules merge with OCR's language checklist**.

![The Rust language fails tests-reviewed with tests/api.rs as evidence.](/packages/screens/open-code-review.png)

Compare the other languages in the same fixture:

| Language | Result | Why |
| --- | --- | --- |
| Shell | standardized | Reviewed with a merged project checklist |
| TypeScript | checklisted | OCR's TypeScript checklist applies, but no project rule does |
| Vue | reviewed | Only OCR's generic checklist applies |
| Go | reviewed | The project rule replaces OCR's Go checklist |
| Python | fails reviewed | OCR reviews the generated `api_pb2.py` |
| CUE | fails reviewed | OCR does not review `.cue` files |

Then open `review-rule:go`. It stops at **effective** because it replaces OCR's checklist, never says what not to comment on, has no CODEOWNERS entry and was written by hand. Set `merge_system_rule: true` on the entry, compile the checklist from your Go standards and add a CODEOWNERS line.

[Package overview](/packages/open-code-review/) · [Parameter reference](/packages/open-code-review/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.19.0/packages/open-code-review/tests)
