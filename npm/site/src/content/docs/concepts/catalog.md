---
title: The catalog
description: Follow a connector record through the manifest to a catalog entity and scorecard.
---

A catalog is the collection of software, people, and other things a portal tracks. Seikika calls each item an **entity**. Each entity has an ID, a kind, and fields.

## How a record becomes a score

The repo starter includes a README that links to a missing runbook. Follow one fact from the checkout to the decision a reviewer makes. [Starter fixture](https://github.com/seikika/seikika/blob/main/examples/repo-portal-starter/fixtures/workspace.ndjson)

<ol class="record-path">
<li><strong>Read the checkout</strong>The workspace connector checks the README and emits a document record. Its list of broken links contains <code>docs/runbook.md</code>.</li>
<li><strong>Map the record</strong>The manifest uses the file path to identify the entity as <code>doc:README.md</code>. Its <code>brokenLinks</code> field carries the missing path.</li>
<li><strong>Explain the failure</strong>The <code>docs</code> scorecard requires an empty list. A reviewer can follow the reported path and restore the runbook or correct the link.</li>
</ol>

[Inspect the fixture report](/connectors/workspace/example/) or [try the check on a file you can change](/start/quickstart/#3-break-a-link-and-catch-the-regression).

Connectors collect facts. [The manifest](/operators/manifest/) defines what the portal does with those facts, including rules and relationships. A portal can also map a repository's ownership claim to a team, then show whether other records support the claim. [Explore a portal](/start/portal/) walks through that example.

Each page on this site becomes a `SitePage` entity in Seikika's own catalog. You can see its results in [this repository's report](/demo/report/). See the [glossary](/concepts/glossary/) for more terms.

## Follow a relationship

On an entity page, a single outgoing relationship can appear as a linked field. For example, a GitLab project's **Namespace** field opens the group that contains it. The group lists the project under **Related entities → Incoming**. [Follow the GitLab fixture](/connectors/gitlab/example/)

For a larger collection, open the [report command in Seikika's published catalog](/report/#entity/command%3Areport). Under **Related entities → Incoming**, find **Mentions command**. Enter `AGENTS.md` in that table’s **Search related entities** box and open the matching document. Each table searches its own relationship. Clear the search to browse all the linked documents again.
