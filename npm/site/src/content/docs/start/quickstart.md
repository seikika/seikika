---
title: Quickstart
description: Audit one existing standard, then use a practice portal to catch and repair a broken link.
sidebar:
  order: 1
---

Start in a repository you already work on. You can do the first step with read access and the tools the team already uses. The [project charter](/philosophy/) explains why adoption starts with an audit. If you already have an expectation to try, [start the practice exercise](#1-create-a-portal).

Want to share a requirement across languages? [Try a testing standard in Python and Rust](/start/openclausespec/). You can explore the decisions in your browser or run the draft verifier locally without setting up a portal.

## Audit your repository

Your first result can fit in a review comment. Record one expectation, why it matters, the evidence you have today, who owns it, and what calls for a check or for judgment.

1. Pick one recent change. Read the code, its review, and the checks that ran. Find a requirement people relied on, including one they checked by hand.
2. Write down who depends on it, what could go wrong, and where it applies. Look for a change that satisfied it and one that failed. If the evidence is missing, record what you would need to decide.
3. Ask the team whether the standard protects the intended outcome and whether they meet it today. Choose one next change and a way to tell whether it helped.

For example, a file rename might lead the team to record this finding.

> New contributors need to reach the setup guide to run their first build. The README still points to the old filename. The docs maintainer owns the fix. A link check can catch another missing file. Ask a new contributor to try the instructions to see whether they work.

Keep the broken link and the repair as examples for the next contributor. Try one more case. Point the link at a page that exists but describes a different tool. A file check can pass while the contributor is still stuck. That is the part to keep in the review.

The exercise below uses a disposable repository to practice that link check. Before you start, put Git and the tools in the Seikika starter configuration on `PATH`. A global Seikika install works from any directory. [Install Seikika globally](/start/install/#install-the-cli-globally)

## 1. Create a portal

Start in a disposable directory so you can edit the practice files freely.

```bash
mkdir seikika-practice && cd seikika-practice
seikika init
```

Press Enter at each prompt to keep the defaults. The wizard writes `.seikika/seikika.yaml` with the Workspace connector and a Markdown link check. When the package prompt shows `[meta-scoring]`, pressing Enter also adds checks for the portal’s own standards. Enter `none` at that prompt to skip packages. Use `seikika init --yes` to accept the defaults in a script. [Meta-scoring package](/packages/meta-scoring/)

For your own portal, pick connectors and packages by number or name. The wizard asks for settings such as the GitHub organization or the files to check. Follow the printed connector guides to install binaries and set any required credentials. If you selected a standards package, run the `seikika install` command the wizard prints to fetch it and write `seikika.lock`. [Connector directory](/connectors/) · [Standards package directory](/packages/)

## 2. Check the setup and record a baseline

Create a working Markdown link, check the setup, and save the first report.

```bash
printf '# Practice\n\nRead the [portal notes](portal.md).\n' > README.md
printf '# Portal notes\n' > portal.md
seikika install .seikika
seikika validate .seikika
seikika report .seikika --baseline .seikika/results.json --update
```

`validate` checks the manifest. The report writes `.seikika/results.json`, your **baseline** of scores and findings. If the report cannot start a connector, run `seikika doctor .seikika` to see which binary is missing. [Install a connector](/start/install/#install-a-connector)

## 3. Break a link and catch the regression

Move the file that `README.md` links to and rerun the check.

```bash
mv portal.md moved-portal.md
seikika report .seikika --baseline .seikika/results.json --ci
```

The command exits with status 1. In the report, the first line shows the README and its scorecard. The next line shows the link target that no longer exists.

```text
✗ worse   doc:README.md · docs
    links-resolve: + portal.md
```

A reviewer now has two ways to clear the finding. Restore the file the link points to, or update the link to its new name. The next step tries the first repair.

## 4. Fix the link and verify the result

```bash
mv moved-portal.md portal.md
seikika report .seikika --baseline .seikika/results.json --ci
```

The check now exits with status 0. You restored the link and kept the original baseline. Seikika calls this comparison a **ratchet** because the baseline can record improvements and catch regressions.

## Next steps

Use the [ratchets guide](/operators/ratchets/) to record an improvement, choose what to enforce, and see results in a report. To use the practice check in CI, follow [Gate pull requests](/operators/ci/). To explore a running catalog, start it with `seikika serve .seikika`. [Explore a running catalog](/start/portal/)
