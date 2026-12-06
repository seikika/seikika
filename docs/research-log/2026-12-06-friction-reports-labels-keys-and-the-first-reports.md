---
date: 2026-12-06
---

# Friction reports: labels, keys and the first reports

`scripts/friction.py` ([friction-reports.md](../design/friction-reports.md),
D01M96BRJD6A4VTSAFRW5QRPRPT) was run against seikika/seikika from a Claude Code cloud session
through `gh api`, at main 7abe7193.

| Step | Result |
|---|---|
| REST behaviour the script relies on | `GET repos/seikika/seikika/issues?state=all&per_page=100` returned 100 items, 93 with a `pull_request` field, so pull requests must be filtered out. Every item has `state_reason` (closed issues here: 7 `completed`, the rest `null`) and a `reactions` object with a `+1` count |
| `labels --dry-run`, then `labels` twice | 14 labels listed, then created (`friction`, 4 `layer:`, 9 `area:`). The second run printed nothing: no label drifted |
| `find KEY --similar`, then `report --dry-run`, for ten keys | No key had an issue. Search found one unrelated title (#275) for one key's words. Each dry run said `would open` |
| `report` for the ten keys | Opened #411–#420, each with `friction`, its `area:` and `layer:maintainer`, and the key and layer as the body's first lines |
| `report --dry-run` for #411's key again | `would comment on #411`. `find` returned #411 alone |
| `audit` | "every friction issue has a key, a layer and their labels; no key is open twice" |

Not verified here: the REST reference itself (docs.github.com does not resolve in this
environment), whether REST accepts a `duplicate` closing reason, and the exact Markdown that the
issue form renders. The parser accepts both `Friction-Key: value` and a `### Friction-Key`
heading, and `audit` names any issue it cannot read. The race path and the reopen path ran only
against the fake GitHub in `scripts/test_friction.py`.

The ten reports are the friction this session met while landing #409:

| Issue | Key |
|---|---|
| #411 | `tools/bats-download-blocked-in-cloud` |
| #412 | `tools/ci-tools-reinstalls` |
| #413 | `helpers/sync-main-aborts-on-conflict` |
| #414 | `helpers/review-candidate-not-reproducible` |
| #415 | `tasks/run-script-not-executable` |
| #416 | `tasks/usage-args-unquoted` |
| #417 | `checks/language-coverage-dirty-tree-traceback` |
| #418 | `checks/pre-edit-shallow-clone` |
| #419 | `build/facts-tests-skipped-without-feature` |
| #420 | `environment/self-report-setup-no-local-env` |
