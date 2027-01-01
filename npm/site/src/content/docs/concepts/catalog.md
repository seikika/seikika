---
title: The catalog
description: Follow a connector record through the manifest to a catalog entity and scorecard.
---

When you look up a service, you might want to find its owner, the repository that contains its code and the last check that failed. A **catalog** brings these records together. Each item you can look up is an **entity**. Its ID tells you which one, its kind tells you what it represents, and its fields hold the details.

## How a record becomes a score

A reviewer sees a failed check on a README. Where did the missing filename come from? Follow it through the [starter repository's recorded inputs](https://github.com/seikika/seikika/blob/main/examples/repo-portal-starter/fixtures/workspace.ndjson).

<ol class="record-path">
<li><strong>Read the checkout</strong>The workspace connector checks the README and emits a document record. Its list of broken links contains <code>docs/runbook.md</code>.</li>
<li><strong>Map the record</strong>The manifest uses the file path to identify the entity as <code>doc:README.md</code>. Its <code>brokenLinks</code> field carries the missing path.</li>
<li><strong>Explain the failure</strong>The <code>docs</code> scorecard requires an empty list. A reviewer can follow the reported path and restore the runbook or correct the link.</li>
</ol>

[Inspect the fixture report](/connectors/workspace/example/) or [try the check on a file you can change](/start/quickstart/#3-break-a-link-and-catch-the-regression).

Connectors collect facts. [The manifest](/operators/manifest/) defines what the portal does with those facts, including rules and relationships. A portal can also map a repository's ownership claim to a team, then show whether other records support the claim. [Explore a portal](/start/portal/) walks through that example.

Seikika declares a few kinds itself in every portal, such as `Group`, `User`, `Scorecard` and `Action`. See the [reserved kinds](https://seikika.com/next/reference/reserved-kinds/) for what each one holds and how to fill it.

Each page on this site becomes a `SitePage` entity in Seikika's own catalog. You can see its results in [this repository's report](/demo/report/). See the [glossary](/concepts/glossary/) for more terms.
