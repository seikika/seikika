---
date: 2026-12-06
---

# Shell, local-code-review and infrastructure run their own code


**Result:** all 19 first-party packages now reach gold on `maintainer-package-contract`. The last
three leaked a script name through a command parameter. They now run their adapter as
`${seikika:package}/…`, and portals that still set the old parameter keep working.

| Package | Consumer sets now | Old parameter | What the old value does now |
|---|---|---|---|
| `shell` | `files` (default `["*.sh"]`) | `command`, deprecated | The pathspecs after `check-shell.py` are checked, with a note on stderr. Any other program is a usage error, since the old description promised only `check-shell.py`. |
| `local-code-review` | `revision` (default `HEAD`) | `evidenceCommand`, deprecated | A value that runs `review.py evidence [REV]` scores that revision. Any other command runs as the consumer's own producer, as its old description allowed. |
| `infrastructure` | `inventory`, `receipts`, `maxAge` | `command`, kept | It is for the consumer's own producer. A value that names `collect.py` runs the pinned adapter with its arguments, with a note that it can be dropped. |

`maxAge` has no `tighten:`. The crate rejects any value that moves against that direction from the
default, and a consumer on a weekly interval had set `--max-age=604800`, so the rule would have
broken that consumer.

## Checks run

| Check | Result |
|---|---|
| `bats tests/shell` (Bats 1.12.0 from npm, ShellCheck 0.11.0, shfmt 3.12.0) | 10 ok, 3 of them new: `--files`, the legacy pathspecs, and a legacy non-adapter command |
| `python3 packages/local-code-review/tests/test_review.py` | 5 ok, 4 new |
| `python3 packages/infrastructure/tests/test_collector.py` and `test_gate.py` (copies `examples/portal.yaml`, which no longer names `collect.py`) | 10 and 1 ok |
| `seikika test` on the three packages' tests and on `.seikika` | 3, 2, 21 and 255 passed |
| `seikika report .seikika/commit-review --all` | the latest commit reaches `reviewed` through the token path |
| `pnpm --silent verify:package` on the three packages | every stage passed |
| `scripts/py_coverage.py` | uncovered lines in `collect.py` fell from 14 to 6 |
| Live `inspect-packages.py` over `packages/*` | `leakedFiles` empty for every package |

Open Code Review found that matching the helper by suffix (`endswith("review.py")`) took a consumer's `ocr-review.py` for the helper; both packages now compare the file name exactly. It also found that a missing producer raised a traceback, and that infrastructure's old `command` kept running a vendored copy rather than the pinned adapter. All three are fixed, with tests.

The infrastructure README first said "a copied `collect.py`" in its migration note. The copy
heuristic counted that as a copy step. The note now says "names `collect.py`".
