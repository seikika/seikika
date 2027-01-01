---
title: Quickstart
description: Audit one existing standard, then use a practice portal to catch and repair a broken link.
sidebar:
  order: 1
---

The easiest way to get a feel for Seikika is to try it on a repository you already know. You can do the [first audit](#audit-your-repository) with read access, without changing your team's continuous integration (CI) pipeline. The [project charter](/philosophy/) explains why we start there.

Already have a standard in mind? [Skip to the practice exercise](#1-create-a-portal). You'll work in a disposable repository.

Want to share a requirement across languages? [Try a testing standard in Python and Rust](/start/openclausespec/). You can explore the decisions in your browser or run the draft verifier locally without setting up a portal.

## Audit your repository

You probably already have engineering standards. Some are written down in your contributing guide, some are enforced by your CI pipeline, and some live in the heads of your more experienced engineers.

1. Read the comments on a recently merged pull request. Look for something a reviewer asked the author to change.
2. Check your contributing guide and CI configuration. How would the next contributor know about that requirement? Ask a reviewer what they look for.
3. Find a change that met the requirement and one that missed it. Write down who depends on it, what could go wrong and what evidence would help you tell the difference.

Suppose your team requires a rollback plan for every database migration. A check could flag a missing plan. If a migration drops a column, a reviewer still needs to ask how the team would recover the data.

Your first audit can fit in a review comment. Name the requirement, who owns it and one thing you'll try on the next change. Decide how you'll tell whether it helped.

The practice repository has a smaller problem you can reproduce without a database. Someone renamed a file and left the old link in the README.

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

`validate` checks the manifest. Save the results of your first scan with `--update`. The report writes `.seikika/results.json`, your **baseline** of scores and findings. If the report cannot start a connector, run `seikika doctor .seikika` to see which binary is missing. [Install a connector](/start/install/#install-a-connector)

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

The check now exits with status 0. You restored the link and kept the original baseline. Seikika compares each run against that baseline to catch regressions. We call this comparison a **ratchet**.

Now try linking to a real setup guide for the wrong tool. The check can pass but the contributor still can't build the project. What would you ask a reviewer to verify?

## Next steps

Use the [ratchets guide](/operators/ratchets/) to record an improvement, choose what to enforce, and see results in a report. To use the practice check in CI, follow [Gate pull requests](/operators/ci/). To explore a running catalog, start it with `seikika serve .seikika`. [Explore a running catalog](/start/portal/)
