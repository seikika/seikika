---
title: This repository, scored
description: Trace a rule through Seikika’s software guide, review the rule itself and share a finding with its evidence.
---

Look up a file you’ve read in these docs. You can see the checks Seikika maintainers use when they review a change to that file. This report is a snapshot of Seikika’s own repository.

## Find your way into the code

Start with a question. [How does a rule reach this report?](/report/#overview?view=guide)
Follow the four Rust crates in the suggested reading order. Search a
filename to see which records describe it. The file counts can overlap.
Open **Connections** to see relationships the project actually published.

For a different codebase, [follow an authorization check through OpenFGA](/reports/openfga.html#overview?view=guide).
The example uses version 1.23.0. Search for `release.yaml`, open the
workflow’s connections and expand the checks on that record. A dependency
tells you what the workflow uses. The pinning check tells you which
references the scanner flagged.

## Review the rule itself

A rule that rejects every document can pass a suite of tests that expects
only failures. [Inspect the citation rule](/report/#overview?view=standards&entity=rule%3Aseikika%2Fmaintainer-docs%2Fcites-sources).
Look for the checks on fixture outcomes and test expectations. Seeing
a passing result once is different from requiring it on every test run.

Choose [Review standards](/report/#overview?view=standards) to find other
rules with failed checks or missing evidence. Unrated definitions have
no applicable quality results here. To run this review in your own portal,
start with the [meta-scoring package](/packages/meta-scoring/).

## Try a change

The [saved report](/report/#actions) shows what each action is designed
to do. To request a change, open the running portal, select a target,
preview the inputs and check who needs to approve it. Practice with the
[action playground](/action-playground/). Finish the executor job and
then check what evidence the verifier still needs.

## Read the overview

Start with the count under **Checks passed**. A page can contribute several
checks. The percentage counts explicit passes. Checks awaiting a run or a
review stay in the denominator. Skipped checks sit outside it.

The repository level answers a different question. It follows the lowest
level among the standards selected for that decision. A standard whose highest
level is bronze can hold the repository at bronze even when every item passes.
Open **Full overview** to see the individual levels.

## Share a finding

Open the [check map](/report/#overview?view=outcomes), choose a nonzero count
and follow a rule to one item. **Share finding** opens a link to that item
within its rule. Send it to someone who can open the same report.

When a static
report can compute a data ID, the link includes it. Opening that link in a
different edition hides the finding. A match confirms identical report
data in the same JSON order. It cannot prove who published it.

A link
without a data ID follows the current selection. Keep the original HTML
file for a permanent record.

## Inspect a page’s result

1. [Open the public docs scorecard](/report/#scorecard/maintainer-site). Find the rules for local link targets and sidebar reachability.
2. Choose a documentation page in the catalog. Compare its level with the individual rules it passed and the evidence listed for any failing rule.
3. Decide what still needs a person to check. A page can earn gold for its structure while a command on it produces the wrong result. The [writing guide](/maintainers/writing/#make-examples-verifiable) explains how to check that claim.

[Browse the report](/report/) to inspect other scorecards. Use the [organization scorecards](/demo/organization/) to compare sources across repositories, or [Storybook](/storybook/) to explore example interface states. To share the same kind of snapshot for your own project, follow [Generate and host a static report](/operators/publish/).
