---
date: 2026-12-06
---

# Sync main and stale baseline detail

**Conclusion.** Four frictions from babysitting PRs #392–#399 now have a fix in the checkout. `scripts/sync-main.sh` merges `main` and resolves the ratchet baseline the way D95 asks. A stale baseline names the entities `--update` would change. `scripts/check-generated.sh` catches workspace-wide `cargo fmt` drift. `scripts/decision-id.py` reminds you that a new decision needs a guard.

| Friction seen while babysitting | Fix | Checked by |
|---|---|---|
| Each merge of `main` conflicted on `.seikika/results.json`. Resolving it took four manual steps: take theirs, rebuild, `--update`, commit with the review trailer. A clean merge also auto-committed without the trailer. | `scripts/sync-main.sh` merges with `--no-commit --no-ff`. When `results.json` is the only conflict it takes the base's copy. Any other conflict aborts and lists the files, and a merge git refuses outright (an untracked file in the way) prints git's reason. It then runs `check-generated.sh --write` and prints the review candidate and the commit command. | `tests/shell/sync-main.bats` (6 cases, temporary bare origin, regeneration stubbed) |
| `report --ci` said only "out of date", so finding the moved entity took a second run and a JSON diff. | `stale_detail` in `report.rs` prints one line per entity, marked `+`, `-` or `~`, up to 20 lines, then "and N more". | Unit test `a_stale_baseline_lists_what_would_change`; end-to-end test `a_stale_baseline_says_which_entities_moved` |
| PR #393 failed CI on `cargo fmt` in a crate that `-p` never checked. | `check-generated.sh` runs `cargo fmt --all --check`, and `--write` runs `cargo fmt --all`. | Run on this branch: `ok Rust formatting` |
| A decision without a guard fails `maintainer-decision-coverage` only after you push. | `decision-id.py` prints the next steps to stderr, so `id=$(…)` still captures only the id. | `python3 scripts/decision-id.py --self-test`, plus one mint |

**The stale detail on this repo.** I ran `seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json --ci` before writing this entry. It printed:

```text
baseline: no regressions, but .seikika/results.json is out of date (--ci): run with --update and commit it
  + maintainer-docs · doc:docs/research-log/2026-12-06-sync-main-and-stale-baseline-detail.md
```

**Why the script stops before committing.** The `Open-Code-Review` trailer is a maintainer's declaration that a review took place ([local-code-review](../../packages/local-code-review/README.md)). If the script wrote that trailer itself, it would make the declaration on the maintainer's behalf. So it leaves the merge staged and prints `ocr review --commit <candidate>`. `scripts/check-generated.sh` takes 23 s on a warm build, so the regeneration step does not slow the loop.
