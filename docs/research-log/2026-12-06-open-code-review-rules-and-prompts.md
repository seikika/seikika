---
date: 2026-12-06
---

# Open Code Review rules and prompts

**Open Code Review (OCR) gives a project one slot in its prompt: the review checklist for each
file.** It has no shell checklist, and it skipped Seikika's Bats suite before review. A project
`.opencodereview/rule.json` fixes both. A bare `!` in a Bats test is already caught by ShellCheck
(SC2314), but the fast local check did not run ShellCheck on `.bats` files. These findings
support decision [D01M9616437CTVT76DEVSKSVGVW](../decisions/D01M9616437CTVT76DEVSKSVGVW.md).

## Method

- Read the source of OCR v1.14.9 at tag `v1.14.9` (commit `90457245`), cloned from
  github.com/alibaba/open-code-review. The npm package `@alibaba-group/open-code-review@1.14.9`
  reports the same commit (`ocr --version`).
- Ran `ocr rules check` on shell, Bats and Rust paths, and `ocr delegate preview` on a staged
  candidate, before and after adding the project rule file.
- Ran ShellCheck 0.11.0 and Bats 1.12.0 on Bats files with a bare `!`.

## What OCR sends to the model

| Part | Source | What a project can change |
|---|---|---|
| System prompt: role, focus rules, reply limit | `internal/config/template/prompts/main_task_system.md` | Nothing. It says to comment on new code only, and not on code comments unless asked (line 14). |
| User prompt: other changed files, the diffs, then `<user_task>` | `internal/config/template/prompts/main_task_user.md` | The `{{system_rule}}` slot under "### Review Checklist" (lines 16-17) |
| Findings | the `code_comment` tool: content, existing and suggested code, category, severity, path | Nothing |

The checklist for a file is chosen in this order: `--rule`, then `<repo>/.opencodereview/rule.json`,
then `~/.opencodereview/rule.json`, then the built-in rules
(`internal/config/rules/system_rules.json` and `rule_docs/`, 70 files). Within one file, the
first `path` glob that matches wins. A matching rule replaces the built-in checklist unless
`merge_system_rule` is set (`ProjectRuleEntry`, `internal/config/rules/system_rules.go:206-211`).
A `rule` value that is a path to a `.md`, `.txt` or `.markdown` file in the repository is read
as a file, up to 512 KB (`system_rules.go:557`, `:650`).

There is no shell entry in `system_rules.json`, so a `.sh` file gets `default_rule: default.md`
(line 2). That checklist asks about SQL injection and XSS (`rule_docs/default.md:7`).

## Which files OCR reviews

`whyExcluded` (`internal/agent/selection.go:70-101`) applies these checks in order:
1. binary files;
2. secret paths;
3. the user's `exclude`;
4. the user's `include`, which admits a file at once;
5. extensions missing from `internal/config/allowlist/supported_file_types.json`, which lists
   `.sh` but not `.bats` or `.md`;
6. `default_exclude_patterns.json`, which includes `**/tests/**/*.rs` (line 20) and
   `**/fixtures/**` (line 47).

`include` and `exclude` come from the highest-priority rule file that sets either one. They
are not merged across files. `ocr rules check` ignores them, so only `ocr delegate preview`
shows the selection.

Before this change, a preview of a commit that touched `tests/shell/sync-main.bats` listed it
as `excluded: unsupported_ext`. After the change added `include: ["**/*.bats"]`, the preview
of this change's candidate lists `tests/shell/check-shell.bats` as reviewable. It still
excludes `crates/seikika-cli/tests/authoring.rs` (`default_path`) and Markdown
(`unsupported_ext`).

`ocr rules check` after the change:

| Path | Source | Pattern |
|---|---|---|
| `scripts/sync-main.sh` | Project | `**/*.{sh,bash,bats}` |
| `tests/shell/sync-main.bats` | Project | `**/*.{sh,bash,bats}` |
| `plugins/seikika-operator/bin/seikika-mcp` | Project | the path itself |
| `crates/seikika-cli/src/report.rs` | System built-in | `**/*.rs` |

## A bare `!` in Bats

A test whose body is `! true` followed by another command passes under Bats 1.12.0, because
errexit ignores a negated command. ShellCheck 0.11.0 reports SC2314 (error) for that line,
"In Bats, ! does not cause a test failure". When `! true` is the test's last command, Bats
fails the test and ShellCheck reports nothing, which is correct. `tests/shell/check-shell.bats`
now checks that the fast check fails on the first case and passes `run ! false`.

## The first assessment under the shell rubric

The first draft of the assessment of `scripts/sync-main.sh` failed `documented-contract`: the
header named no exit statuses and no required tools. The rubric's passing example claimed it
did. This change adds both to the header. The recorded assessment is of the updated file.
