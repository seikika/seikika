# Open Code Review configuration standard

[Check which files have review rules](https://seikika.com/packages/open-code-review/).

The package scores how
[Open Code Review](https://github.com/alibaba/open-code-review) (OCR)
would review each language in a repository, and whether each project
rule in `.opencodereview/rule.json` takes effect. It is about
**a tool**: a fitting, `review-coverage.py`, runs OCR's own file
selection and rule lookup, and tokei counts the languages. Seikika
carries, pins and reports the result. The fitting's output is what
`ocr scan --preview` and `ocr delegate rule` print, so the same facts
are available without Seikika.

The report answers three questions before a team relies on an AI
reviewer:

1. Does every language tokei counts reach OCR's review, tests included
   and generated files left out?
2. Does each language get a checklist for that language, which keeps
   OCR's built-in rules and adds the team's own?
3. Does each project rule match files, win for them, say what tools
   already enforce, have an owner, and come from the team's documented
   standards?

The report does not call a model. It reads the configuration and asks
OCR how it would apply it.

## Read the scores

| Scorecard          | Kind             | Level        | Rule                      | Fails when                                                                  |
| ------------------ | ---------------- | ------------ | ------------------------- | --------------------------------------------------------------------------- |
| `<name>-languages` | `Language`       | reviewed     | `reviewable`              | OCR skips files in the language for an unsupported extension                |
|                    |                  |              | `tests-reviewed`          | OCR's default exclusions skip test files, such as `**/tests/**/*.rs`        |
|                    |                  |              | `generated-skipped`       | OCR reviews a file `.gitattributes` marks `linguist-generated`              |
|                    |                  | checklisted  | `language-checklist`      | A reviewed file gets only OCR's generic checklist                           |
|                    |                  |              | `keeps-system-rules`      | A project rule replaces OCR's checklist for the language instead of merging |
|                    |                  | standardized | `project-standards`       | A reviewed file has no project rule                                         |
| `<name>-rules`     | `ReviewRule`     | effective    | `matches-files`           | The entry's glob matches no tracked file                                    |
|                    |                  |              | `takes-effect`            | An earlier entry matches every file this one does                           |
|                    |                  |              | `readable`                | The checklist file is missing or over OCR's 512 KiB limit                   |
|                    |                  | grounded     | `keeps-system-rules`      | The entry replaces built-in checklists without `merge_system_rule`          |
|                    |                  |              | `defers-to-tools`         | The checklist never says what not to comment on                             |
|                    |                  |              | `owned`                   | CODEOWNERS names no owner for `rule.json` or the checklist                  |
|                    |                  | compiled     | `compiled-from-standards` | The checklist was written by hand, not by `seikika skills compile`          |

The rubric `<name>-checklist` judges what a script cannot: whether each
item is testable from the diff, leaves tools alone, adds what the
project needs, asks for actionable findings, and reads without following
links. Assess a rule with
`seikika assess brief review-rule:<key> --rubric <name>-checklist`.

A language is scored when tokei counts at least `minCode` lines of code
in it and does not treat it as prose; Markdown and other literate
languages are skipped.

## Configure OCR to pass

1. Run `seikika report .seikika --all` and open `<name>-languages`. Each
   failing rule lists one entry per kind of file, such as `*.rs (such as
   tests/api.rs)`, so another file of a kind that already fails does not grow
   the evidence the ratchet compares.
2. For a language OCR cannot review, add its glob to `include` in
   `.opencodereview/rule.json` and a rule entry with a checklist for it.
3. Add the test globs OCR's defaults exclude to `include`, and the
   generated paths to `exclude`.
4. For each language, add a rule entry whose `path` glob covers its
   files. Where OCR has a built-in checklist, such as `**/*.rs`, set
   `merge_system_rule: true` so the project's items are added to it.
   Order specific globs before broad ones: OCR uses the first entry that
   matches.
5. Compile each checklist from the scorecard and rubric that govern the
   language, so CI, agents and the reviewer read one source:
   `seikika skills compile RECIPE --format review-rule --out-dir .opencodereview/rules`.
   The compiled checklist lists what tools enforce under a heading that
   tells the reviewer not to comment on it. Check it in CI with
   `--check`.
6. Add `/.opencodereview/ @your-team` to CODEOWNERS, so a change cannot
   rewrite the instructions that review it.
7. Rerun the report and assess each rule against `<name>-checklist`.

## Use it

Choose a Git commit or release containing this directory and include the
package. The fitting needs `python3`, `git` and `ocr` 1.14.9 on PATH;
tokei is linked into Seikika.

```yaml
languages: {}
include:
  - package: github:seikika/seikika/packages/open-code-review@<ref>
    with: {exclude: [experiments/, vendor/], skipLanguages: [json]}
```

Run `seikika install .seikika`, install OCR with
`seikika tools config .seikika --for mise` or
`npm i -g @alibaba-group/open-code-review@1.14.9`, then
`seikika doctor .seikika` and `seikika report .seikika --all`. The
report rates each of the core's `Language` entities, with OCR's
coverage under `ocr`, and shows one `ReviewRule` per entry in
`rule.json`. The portal needs a `languages` section, even
`languages: {}`, so the core creates the languages; `skipLanguages`
names their Linguist slugs, such as `shell` or `svg`
([shared language and unit records](../../docs/decisions/D01M9G7X9HH856F7EC2M41ZZ1SE.md)). Set `name` to a distinct value when you include
the package more than once, and `track` and `owner` to place the
scorecards in your portal.

## The practices and their evidence

| Practice                                                                  | Rule or criterion                                                  | Source                                                                                                                    |
| ------------------------------------------------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| Scope instructions to paths, and check each glob matches files            | `matches-files`, `takes-effect`                                    | OCR rule matching, first match wins: `internal/config/rules`; GitHub Copilot and CodeRabbit path instructions (secondary) |
| Keep the reviewer's built-in language expertise when adding project rules | `keeps-system-rules` (both scorecards)                             | OCR `merge_system_rule`: `internal/config/rules/system_rules.go`                                                          |
| Review tests; leave out generated, vendored and lock files                | `tests-reviewed`, `generated-skipped`                              | OCR `default_exclude_patterns.json`; GitHub Linguist `linguist-generated`                                                 |
| Leave what linters decide to the linters; say what not to report          | `defers-to-tools`, `leaves-tools-alone`                            | Static analysis plus LLM review improves results: arXiv:2502.06633 (secondary, abstract only)                             |
| Short, testable items with examples, an explicit bar                      | `testable-criteria`, `readable`                                    | OCR 512 KiB rule limit; BitsAI-CR's rule taxonomy and filtering, arXiv:2501.15134 (secondary)                             |
| Comments that cite a line and say what to change                          | `actionable-findings`                                              | AI review comments addressed in 0.9–19.2% of cases against about 60% for human comments, arXiv:2508.18771 (secondary)     |
| Ground the reviewer in the project's own standards                        | `project-standards`, `compiled-from-standards`, `project-specific` | Industrial LLM review at scale, arXiv:2412.18531 (secondary)                                                              |
| Instructions the reviewer can read without browsing                       | `self-contained`                                                   | OCR reads the checklist into the prompt and does not fetch links                                                          |
| Instructions from a trusted owner, not from the branch under review       | `owned`                                                            | GitHub CODEOWNERS; prompt injection through repository content                                                            |

The research behind the table, with the hosts that could not be read, is
in the [research log](
  ../../docs/research-log/2026-12-06-open-code-review-coverage-standard.md
).

Some practices are not measured here: whether findings are verified
before they are posted, severity calibration, skipping noisy runs, and
how often maintainers act on the comments. They need review outcomes,
which OCR does not record.

## Limits and compatibility

- The fitting is tested against OCR 1.14.9. It reads
  `ocr scan --preview
  --format json` and
  `ocr delegate rule --format json`, and recognises a merged rule by
  OCR's "## System-Specific Rules" heading. A later OCR that changes
  either can change the facts; the pinned tool keeps them stable.
- OCR runs with `HOME` set to an empty directory, so a maintainer's
  `~/.opencodereview/rule.json` does not change the result. The report
  describes what the repository configures, not one person's setup.
- A file is a test when a directory in its path is `test`, `tests`,
  `__tests__`, `spec`, `specs` or `e2e`, or its name matches a common
  test pattern such as `test_*.py`, `*_test.go`, `*.spec.ts` or
  `*.bats`.
- `defersToTools` looks for "do not comment", "don't report" or "never
  flag" in the checklist. The rubric's `leaves-tools-alone` criterion
  judges whether the list is right.
- The public surface is the parameters, the three kinds' fields, the
  rule names and the rubric's criteria. A renamed parameter keeps
  working, marked `deprecated:` with its replacement, until the next
  major version.

## Verify changes to the package

Run `seikika validate packages/open-code-review/tests` and
`seikika test packages/open-code-review/tests` to check every rule
against fixtures, then
`python3 -m unittest discover packages/open-code-review/tests` to run
the fitting against a scratch repository with the pinned OCR.

## Sources

- [Open Code Review](https://github.com/alibaba/open-code-review): rule
  configuration, system rules and default exclusions, v1.14.9
- [tokei](https://github.com/XAMPPRocky/tokei): language detection and
  counts
- [GitHub CODEOWNERS syntax](
    https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners
  )
- [GitHub Linguist overrides](
    https://github.com/github-linguist/linguist/blob/main/docs/overrides.md
  )

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `minCode` and which languages need review rules.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/open-code-review/tests` and inspect the 20 fixture checks.
This check covers Open Code Review rule mappings. Verify other provider versions separately.
A matched glob cannot prove a review actually ran. Inspect the workflow and the review result.
