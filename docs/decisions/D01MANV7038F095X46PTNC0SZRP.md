---
id: D01MANV7038F095X46PTNC0SZRP
decided: 2026-12-25T06:00:00Z
---

# Documents hang off catalog entities and share their permissions

## Context and Problem Statement

Backstage shows component documentation, API definitions and search over both. The
[comparison](../../experiments/backstage-compare/RESULTS.md) recorded all three as gaps. This
closes them.

Owner: the maintainers, for the operator and user SDLC layers.

## Decision Outcome

1. **A kind declares its documents.** `kinds[].documents[]` maps a connector's records to pages,
   API definitions and images of an entity, with CEL, as `map` does for fields. Core has no
   TechDocs or Backstage concept; the [git-files connector](../../crates/seikika-connector-git-files/README.md)
   and the [Backstage package](../../packages/backstage/README.md) carry those.
2. **A document has its entity's permissions, and optionally a facet.** Someone who may not view
   the entity gets the answer for one that does not exist. Lists, links between pages and search
   leave the document out.
3. **Search filters before it ranks or counts.** Term weights and totals come from the matches
   the caller may see, so neither betrays a hidden page.
4. **Pages are untrusted and never become HTML.** The server parses Markdown to a typed tree. The
   browser builds a fixed set of elements and puts strings in text nodes. Raw HTML keeps only its
   text. Links lead to `http`, `https`, `mailto` or another page the reader may open. An image on
   another host becomes a link, because loading it would tell that host who reads the page.
5. **Nothing builds.** The connector reads Markdown and `mkdocs.yml` as files. MkDocs and its
   plugins do not run, so a page that needs a plugin shows its source text.
6. **Documents are not fields.** Rules, scorecards, reports and federated publications do not read
   or carry them.

## Considered Options

Rejected:

- Hosting the HTML that TechDocs builds. It needs a Python build, storage and a sanitizer whose
  every miss is a script in the portal's origin.
- Sanitized HTML from a Markdown library. A list of what is allowed to exist is easier to check
  than a list of what is removed.
- Storing documents in a field. Every report, rule and publication would carry them, and a facet
  would hide a whole site or none of it.
- Swagger UI or Redoc. Either is larger than the rest of the portal's scripts together with its
  styles, and needs a weaker content security policy.
- tantivy or Postgres full-text search. An in-process scan answered in about 40 ms over
  Backstage's own 779 pages, 22 MB of Markdown
  ([record](../research-log/2026-12-25-backstage-techdocs-in-a-portal.md)).

## Confirmation

Reopen when a portal's documents no longer fit in memory or searches pass 200 ms, or when teams
that move from TechDocs depend on a plugin whose output matters.

Extends plan §4.4 ahead of its phase. Design: [documents](../design/documents.md).
