---
title: Local Open Code Review
description: Review staged changes before committing and check that the Git commit carries a matching review attestation.
sidebar:
  label: Overview
  order: 1
---

A maintainer can edit a file after running Open Code Review. To check what they actually committed, the package compares the recorded local review with the diff against the commit’s first parent. The scorecard identifies the commit and shows whether it passed.

## Review staged changes

Install Open Code Review and stage the intended changes with Git. Set `SEIKIKA` to a clone of the Seikika source at the release you pin in your portal, such as `v0.22.0`. From the repository root, run the following commands with a configured OCR provider.

```sh
review="$SEIKIKA/packages/local-code-review/review.py"
candidate=$(python3 "$review" candidate)
ocr review --commit "$candidate"
```

A reviewing agent can also use OCR's delegate mode. The package guide explains how to review the selected files, resolve findings, and prepare a new candidate if the staged changes move. [Package guide](https://github.com/seikika/seikika/tree/main/packages/local-code-review)

After completing the review, attach its trailer to the commit.

```sh
trailer=$(python3 "$review" trailer "$candidate") &&
  git commit --trailer "$trailer" -m "Describe the change"
```

## Verify the committed diff

Add this include to your repository's portal manifest at `.seikika/seikika.yaml`.

```yaml
include:
  - package: github:seikika/seikika/packages/local-code-review@v0.22.0
```

Seikika runs the package's own helper, which needs `python3` and `git` on PATH. It scores `HEAD`. Set the `revision` parameter to score another commit.

If your portal still sets `evidenceCommand`, replace it with `revision`. Run `seikika report .seikika --all` from the checkout root. Find the commit ID under **Local review before committing**.

A matching review earns **reviewed**. If the rule fails, inspect the commit trailer and review the current staged diff before amending. The report reads local Git evidence and does not call a model.
