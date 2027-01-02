---
title: File size
description: Limit the number of lines in selected files and catch new or growing violations in CI.
sidebar:
  label: Overview
  order: 1
---

If you set a line limit for production TypeScript, you may want to leave the tests out of the count. Choose which files to check. For each one, `file-size` reports the line count, how far it exceeds the limit and a suggested fix.

## Configure the limit

You need the [published Seikika CLI](/start/install/), `seikika-facts` and the [Runner connector](/connectors/runner/). Add this entry to your portal manifest. Change `files` to the paths you want to measure and set `limit` to the largest acceptable line count. Patterns are relative to the checkout root. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/file-size@v0.23.0
    with:
      files: ["src/**/*.ts"]
      exclude: ["**/*.test.ts"]
      limit: 400
```

Use `exempt` to record a reason for a file that should still be measured but can exceed the limit. To apply two different limits, give each include a distinct `name` and PascalCase `kind`.

## Verify the check

From the checkout root, run `seikika report .seikika --all` after installation. Look for the `file-size` scorecard and check the line count of one matching file. With the default `name`, the `file-size-zero` campaign tracks the files and lines over the limit. A saved baseline lets CI flag a new violation or a file that grows further over the limit.

If the scorecard has no files, check the working directory and the `files` and `exclude` patterns. [Parameter reference](/packages/file-size/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.23.0/packages/file-size/tests)
