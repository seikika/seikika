---
name: seikika-repository-workflow
description: >-
  Use a repository's Seikika standards before editing, committing, pushing or
  opening a pull request. Use when setting up local Git checks, resolving
  applicable standards, or interpreting a blocked lifecycle plan.
license: MIT
---

# Work with repository standards

[Configure the repository skill and Git hooks](https://seikika.com/agents/repository-workflow/).

1. From the Git root, find the portal, baseline and check commands used by CI. The examples assume
   `.seikika/` and `.seikika/results.json`. Read `AGENTS.md`, workflow definitions and existing hook
   configuration. If the repository has no portal, audit an existing requirement with the team
   before adopting a check. Follow the [quickstart](https://seikika.com/start/quickstart/).
2. Use the same CLI version, connectors, package lock and settings as CI. Run
   `seikika doctor .seikika` to diagnose missing tools. If the repository commits a
   `seikika.lock`, use `seikika install .seikika --frozen`.
3. Before editing, run preflight for each distinct scope. Replace `README.md` with the actual
   path. Read the rules, owners, review criteria and consumer commands. Resolve pending scope
   again after saving.

   ```sh
   seikika skills preflight README.md --portal .seikika
   ```
4. During the edit, run the listed consumer checks. Run
   `seikika lifecycle plan --portal .seikika --at draft` if the portal assigns draft checks.
5. Before committing, stage the intended files and run
   `seikika lifecycle plan --portal .seikika --at pre-commit`. This evaluates the staged Git tree.
   Exit 1 means a required check or judgment blocks the commit. Read the findings, fix the
   evidence or record an authorized judgment, restage and rerun. On error (exit 2), check the
   portal location and connector availability.
   An empty plan means the portal assigns no checks to that stage. Existing failures in a
   required scope also block. If you are setting up a repository with known findings, start with
   advisory checks and use its reviewed baseline to catch regressions.
6. Before pushing, use the repository's existing hook or run the pre-PR plan and baseline
   comparison on the branch tip. Before opening a PR, confirm what CI requires and report what
   passed, what remains due and what evidence you inspected.

## Set up optional local hooks

When asked to configure checks, inspect `git config --get core.hooksPath`, the active Git hooks
and any hook manager. Add the checks to the existing runner, preserving its other checks. For
a repository without a hook runner, review the [pre-commit](assets/pre-commit) and
[pre-push](assets/pre-push) templates with the team. Both need Git, the Seikika CLI and its
connectors. The push template checks each outgoing branch tip in a detached worktree. Adjust
paths and connector inputs to match the repository. Follow the
[setup guide](https://seikika.com/agents/repository-workflow/#wire-the-checks-into-git) to enable
them and compare the results with CI.

Use the committed baseline to diagnose a regression. Save a new baseline only for a policy
change or an intentional, reviewed improvement. Keep enforcement and evidence collection in
CI so its checks also run on contributions made without local hooks.
