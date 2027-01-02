---
title: Pattern count
description: Record where a regular expression matches files and stop pull requests from adding matches.
sidebar:
  label: Overview
  order: 1
---

If you’re retiring a function, search for its name with `pattern-count`. Each match includes a line number. To distinguish a call from a mention in a comment, use the [Semgrep package](/packages/semgrep/) to match the structure of the code.

## Choose a pattern

You need the [published Seikika CLI](/start/install/), `seikika-facts` and the [Runner connector](/connectors/runner/). Add this entry to your portal manifest. Adapt the file patterns and the regular expression to your repository. Single quotes preserve backslashes in the YAML pattern. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/pattern-count@v0.22.0
    with:
      files: ["src/**/*.ts"]
      pattern: '\bconsole\.(log|debug)\('
      fix: Use the project logger.
```

The package uses Rust regular expression syntax. You can add `exclude` globs for paths to skip and `exempt` entries with reasons for specific files. [Regular expression syntax](https://docs.rs/regex/latest/regex/#syntax)

## Verify the matches

From the checkout root, run `seikika report .seikika -o failures`. The `pattern-count` scorecard reports failing files with matching line numbers and the fix you set. In a disposable checkout, add one matching line and check that the report lists it. Save a baseline to catch new matches in CI.

If a known match is missing, check the file glob and quote the expression in YAML. Review the pattern on representative code before making it a CI gate. [Parameter reference](/packages/pattern-count/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.22.0/packages/pattern-count/tests)
