---
title: Worked example — Read why a scorecard review failed
description: "A maintainer finds a failed agent review of a scorecard and decides what to fix first."
sidebar:
  label: Worked example
  order: 3
---

A maintainer owns a scorecard that an agent reviewed against the scorecard-quality rubric. The meta-standard page says one review fails. Which criterion failed, why, and which findings are still open?

## What the operator connects

Nothing: the core declares the Assessments connector in every portal as `seikika-assessments`, reading `assessments/` next to the manifest. The meta-scoring package catalogs the findings it reports and scores whether each can be acted on. [Configuration reference](/connectors/assessments/reference/)

## Read the result

From a Seikika source checkout on `main`, build the CLI, then replay the meta-scoring package’s test portal. Its fixture holds six reviews in different states: fresh, written against an older rubric, incomplete, and one that fails. Open the generated HTML file in your browser. [Build the CLI](/start/install/#build-from-source)

```sh
cargo build -p seikika-cli
target/debug/seikika report packages/meta-scoring/tests --fixtures -o html --out assessments-report.html
```

Open **Meta-standard** and follow **Meta-standard assessments**, which reports that one run fails. Open `meta-package-test/open-finding`. Under **Verdict**, the review fails with 3 of 4 criteria passed, and **One concern** fails with the reviewer’s reason.

![The verdict of the open-finding review: Fail, 3 of 4 criteria passed, with One concern failing and Levels are a ladder, No obvious gap and Actionable passing.](/connectors/screens/assessments.png)

Then open **Catalog → Finding** for the findings this subject still has open. Each names its criterion, verdict and the date it was first raised. Fix the scorecard, then re-assess it with `seikika assess brief` and `seikika assess check`. A finding closes only when a fresh assessment passes its criterion. Compare `meta-package-test/stale-rubric`, which passes but was written against an older rubric, so its verdict needs a new review before you rely on it.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/packages/meta-scoring/tests) · [Assess a catalog entity](/operators/assessments/) · [Connector overview](/connectors/assessments/)
