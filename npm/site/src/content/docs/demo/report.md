---
title: This repository, scored
description: Explore Seikika’s standalone HTML report and check how a documentation page earned its score.
---

This is the snapshot Seikika publishes from its own repository. You can inspect the same checks maintainers use when reviewing a docs change.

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
within its rule. Send it to someone who can open the same report. A link
identifies a selection and can stop matching after a refresh. Keep the
original HTML file if you need a permanent record.

## Inspect a page’s result

1. [Open the public docs scorecard](/report/#scorecard/maintainer-site). Find the rules for local link targets and sidebar reachability.
2. Choose a documentation page in the catalog. Compare its level with the individual rules it passed and the evidence listed for any failing rule.
3. Decide what still needs a person to check. A page can earn gold for its structure while a command on it produces the wrong result. The [writing guide](/maintainers/writing/#make-examples-verifiable) explains how to check that claim.

[Browse the report](/report/) to inspect other scorecards. Use the [organization scorecards](/demo/organization/) to compare sources across repositories, or [Storybook](/storybook/) to explore example interface states. To share the same kind of snapshot for your own project, follow [Generate and host a static report](/operators/publish/).
