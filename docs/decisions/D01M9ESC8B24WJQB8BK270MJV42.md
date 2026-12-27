---
id: D01M9ESC8B24WJQB8BK270MJV42
decided: 2026-12-10
---

# Require an inventory for language ratchets

## Decision Outcome

A minimum level for new languages requires a configured and collected
language inventory. Each successful scan emits its repository unit, even in
an empty checkout. The gate uses that record to detect skipped collection
before it reads or writes the baseline.

The resolver requires an existing directory and the report refreshes language
records on every run. Local report caching keys on the Git checkout, while a
language root or included policy can live outside that checkout. Revision
comparisons require a language root inside the respective worktree. An
operator with an external root can compare against a saved report baseline.

## More Information

[Design](../design/meta-standards.md#314-language) ·
[Consumer verification](../research-log/2026-12-10-portable-language-standards-with-vendored-policy-and-external.md)
