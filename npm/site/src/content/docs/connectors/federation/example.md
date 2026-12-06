---
title: Worked example — Ask a team for a code owner
description: "An organization operator finds the repositories nobody owns before rolling out review standards."
sidebar:
  label: Worked example
  order: 3
---

An organization operator is about to require code-owner review across the organization. Before the rule goes live, which repositories would get no automatic reviewer, and whom should the operator ask to fix each one?

## What the operator connects

The parent portal declares the Federation connector in GitHub organization mode. It reads README, LICENSE and CODEOWNERS on each repository’s default branch through the GitHub API, without cloning anything. The organization’s Repository basics scorecard turns those facts into rules. [Configuration reference](/connectors/federation/reference/)

## Read the result

From a Seikika source checkout on `main`, build the CLI, then replay the example organization’s fixture. The fixture is a recorded read of twelve sample repositories, so the replay needs no GitHub token and no connector binary. Open the generated HTML file in your browser. [Build the CLI](/start/install/#build-from-source)

```sh
cargo build -p seikika-cli
target/debug/seikika report examples/github-org-federation --fixtures -o html --out organization-report.html
```

Open **Catalog → GitHub repository → seikika/no-codeowners**. Under **Repository basics**, the repository is at none: **Has codeowners** fails with “no CODEOWNERS rule names a recognizable owner in .github/, the root or docs/”. Compare it with `seikika/ready`, which reaches silver.

![Repository basics for seikika/no-codeowners: none, with Has codeowners failing for bronze and its fix, add a rule such as * @my-org/my-team to .github/CODEOWNERS.](/connectors/screens/federation.png)

Ask the team that maintains the repository to add a catch-all rule, such as `* @my-org/my-team`, to `.github/CODEOWNERS`. Once it is merged, the next live read from GitHub, without `--fixtures`, reports the repository at bronze or above. If the team keeps its own portal, the repository shows `portalPresent: true`, and you can federate it as a child.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/github-org-federation) · [Organization scorecards](/demo/organization/) · [Connector overview](/connectors/federation/)
