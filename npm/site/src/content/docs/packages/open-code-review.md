---
title: Open Code Review configuration
description: Check that Open Code Review reviews every language against its own checklist, and that each project rule takes effect without discarding OCR's built-in rules.
sidebar:
  label: Overview
  order: 1
---

Use this standard before a team relies on [Open Code Review](https://github.com/alibaba/open-code-review) (OCR) as an AI reviewer. It shows the languages, test files and generated files OCR would skip or review against only its generic checklist. It also checks whether each rule in `.opencodereview/rule.json` matches files, keeps OCR's built-in language checklist and comes from the team's standards. To see how OCR would review each file, the package runs `ocr scan --preview` and `ocr delegate rule`. It does not call a model.

## Configure the package

You need the [published Seikika CLI](/start/install/) with the [Runner](/connectors/runner/) and [tokei](/connectors/tokei/) connectors. The tokei connector counts the languages. You also need `python3`, `git` and OCR 1.14.9 on PATH, and a Git checkout with at least one commit. Add this include to `.seikika/seikika.yaml`:

```yaml
include:
  - package: github:seikika/seikika/packages/open-code-review@v0.10.0
    with:
      exclude: [vendor/]
      skipLanguages: [json]
```

`exclude` takes `.gitignore`-style patterns that tokei skips. `skipLanguages` takes tokei ids, such as `json`, for languages you choose not to review. Install OCR with `npm i -g @alibaba-group/open-code-review@1.14.9`. Then run `seikika report .seikika --all` from the checkout root.

## Read the report

**Languages under AI review** has one row per language tokei counts. Markdown and other prose languages are left out. Each failing rule lists one entry per kind of file with an example path, such as `*.rs (such as tests/api.rs)`. Adding another file of a kind that already fails does not count as a regression.

| Level | Rule | Fails when |
| --- | --- | --- |
| reviewed | `reviewable` | OCR skips the language's extension |
| reviewed | `tests-reviewed` | OCR's default exclusions skip a test file |
| reviewed | `generated-skipped` | OCR reviews a file marked `linguist-generated` |
| checklisted | `language-checklist` | A file gets only OCR's generic checklist |
| checklisted | `keeps-system-rules` | A project rule replaces OCR's checklist for the language |
| standardized | `project-standards` | A reviewed file has no project rule |

**Project review rules take effect** has one row per entry in `rule.json`. An entry reaches *effective* when its glob matches files and an earlier entry does not shadow it. It reaches *grounded* when it merges with OCR's checklist, says what tools already enforce, and CODEOWNERS covers it. It reaches *compiled* when `seikika skills compile --format review-rule` generated it.

## Fix a failing language

1. Add the test globs OCR skips, such as `**/tests/**/*.rs`, to `include` in `.opencodereview/rule.json`. Add generated paths to `exclude`.
2. Add a rule entry for the language. Where OCR has a checklist, such as `**/*.rs`, set `merge_system_rule: true` so your items are added to it. Put specific globs before broad ones, because OCR uses the first entry that matches.
3. Compile the checklist from the scorecard and rubric that govern the language, so CI, agents and the reviewer read the same rules:

   ```sh
   seikika skills compile .seikika/rust/recipe.json \
     --format review-rule \
     --out-dir .opencodereview/rules
   ```

4. Add `/.opencodereview/ @your-team` to CODEOWNERS, so a branch under review cannot rewrite the instructions that review it.
5. Rerun the report. The language reaches **standardized** when every reviewed file gets a merged project checklist.

The `<name>-checklist` rubric covers what the report cannot decide: whether each item can be tested from the diff, whether the checklist leaves lint findings to the tools, and whether findings must cite a line.

## Upgrade to 0.11

From Seikika 0.11, the scorecard rates the portal's own `Language` entities, the ones the core creates from the manifest's `languages` section ([Resolve files to languages and owners](/operators/languages/)). The package no longer declares a separate **Reviewed language** kind, so each language has one page.

1. Add `languages: {}` to the manifest that includes the package, if it has no `languages` section.
2. Write `skipLanguages` as Linguist slugs, the part of a language's ID after `language:`. tokei's `sh` is `shell`, and `json` stays `json`.
3. Read the coverage fields under `ocr`, such as `entity.ocr.reviewedFiles`, and look up a language's score by `language:rust` where you used `review-language:rust`.

A language that tokei counts but Linguist finds in no file, such as code that exists only inside Markdown, is no longer rated.

[Package guide and sources](https://github.com/seikika/seikika/tree/main/packages/open-code-review)
