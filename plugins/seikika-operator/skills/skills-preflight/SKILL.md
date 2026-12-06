---
name: skills-preflight
description: Discover local standards before creating or editing a file. Use when planning a change or checking a changed exemption against the consumer portal.
---

# Find the obligations for a change

1. Work at the checkout root. Choose the portal CI evaluates. For an existing subject you can pass its catalog ID with `--entity` instead of a path.
2. Look up paths whose assignments you need to resolve, including proposed files. Follow the operator’s policy for changes with known scope.

```sh
seikika skills preflight npm/site/src/content/docs/operators/assessments.md --portal .seikika
```

3. Read every applicable scorecard, its rules, owner and track. Check campaign status, targets and rubric evidence. Use the reported CI action and its conditions to identify the baseline gate.
4. For a pending selector, save the file and repeat the lookup. An excluded path is outside that collector. A collected entity can also be outside a particular scorecard. Recheck after a portal change.
5. Inspect each `consumerChecks` command and its expected artifacts. The `not-run` status means preflight discovered the recipe. Run the indicated checks and consumer tests on the saved change. If no matching CI action is identified, inspect the repository's CI configuration. Record gaps in the handoff.
