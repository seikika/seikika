# Test selection

Passing counts can hide omissions. Separate gates cover failures and skips.

- Verify current evidence, scope and provider changes. Project names alone cannot identify targets.
- `finished` is true for the suite.
- `same_target` is true for the exact declared target.
- `passed` counts at least one passing test.
- `deselected` equals zero.

Require strict Booleans then nonnegative integers. Any proven violation fails. Otherwise missing or invalid data means unknown. Pass all checks to certify selection.

**Example** — (true, unknown, 2682, 31000) fails on deselections. Rerun the exact target without exclusions.
