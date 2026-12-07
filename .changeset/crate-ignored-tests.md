---
"seikika": patch
---

The workspace connector's `crate` records now list `#[ignore]`d tests: `explainedIgnores` for those whose `#[ignore = "…"]` reason names a repository file that names the crate and runs its ignored tests with `--ignored` or `--include-ignored` (such as an acceptance script), and `unexplainedIgnores`, with their reason, for the rest.
