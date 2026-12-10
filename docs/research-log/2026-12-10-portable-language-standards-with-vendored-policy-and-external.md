---
date: 2026-12-10
---

# Portable language standards with vendored policy and external roots

The report now requires fresh language inventory for an enforced minimum on
new languages. A skipped scan and a checkout with no programming files both
used to leave the gate with no Language rows. A completed scan emits a
repository unit, including for the empty case. The CLI tests exercise the
missing configuration, skipped scan and successful empty baseline.

I vendored the working-tree `meta-scoring` package and a separate package
with a custom programming language, profile and scorecard in a disposable
Git checkout. The vendored profile still resolved after its upstream was
moved. Preflight from the language root returned the imported scorecard for
an extensionless UTF-8 filename identified by its shebang.

The language root lived alongside the Git checkout. Its only Ruby path was
excluded by exact filename. After establishing the baseline and warming the
report cache, I added a differently named Ruby file beside it. The cache
had reused language records across this kind of edit. The new run found the
uncovered file, left the baseline intact and passed again after I removed
the file. A missing directory and a filename used as the root each produced
an error.

An absolute external root let `report --against HEAD` scan the same live
directory for both sides. It returned zero regressions even though the file
baseline showed a new Ruby gap. The comparison now rejects the external
root. A repeat with the source under the worktree passed before the edit
and found the regression afterward.

## Sources

- [Inventory decision](../decisions/D01M9ESC8B24WJQB8BK270MJV42.md) · [CLI regression tests](../../crates/seikika-cli/tests/resolve.rs)
- [Nested portal and Git package checks](2026-12-10-closing-the-self-portal-programming-language-gaps.md)
