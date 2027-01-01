---
title: Show documentation and APIs
description: Display existing Backstage TechDocs folders, decision records, READMEs and OpenAPI files in a portal, searchable by the people who may read them.
availability:
  requires: [entity-documents]
---

When a developer finds a service in the catalog, they can read its Markdown guides and inspect its API operations there too. The portal reads the files Backstage already uses. You can keep the repository layout and skip a separate documentation build.

You need a portal with the [Git files connector](/connectors/git-files/reference/) and repositories that contain `catalog-info.yaml`. From release 0.21, they can also be on [GitLab, Azure DevOps or Bitbucket](/operators/code-hosts/).

## Check what a repository provides

The connector looks at three places in each catalog file.

| In `catalog-info.yaml` | What the portal shows |
|---|---|
| The annotation `backstage.io/techdocs-ref: dir:.` | Every Markdown page and image in `docs`, in the order `nav` gives in `mkdocs.yml` |
| The annotation `backstage.io/adr-location: docs/adr` | Every Markdown file in that folder, under **Decisions**. The value can also be the folder's address on GitHub, if it is in the same repository |
| An API's `spec.definition`, written inline or as `$text: ./openapi.yaml` | Each operation with its parameters, bodies and responses, for OpenAPI 3 and Swagger 2. A JSON body has an example to copy, made from the schema where the author gave none |

A Mermaid block in a page shows as a diagram, with its source below it. AsyncAPI, GraphQL and gRPC definitions show as text. A `url:` TechDocs reference is skipped with a warning in the connector's log.

## Read the documents

Turn on `documents` and add `document` to the connector's `records`.

```yaml
connectors:
  - name: git-files
    package: builtin:git-files
    runtime: in-image
    config:
      org: acme
      token: ${env:GITHUB_TOKEN}
      splitKinds: true
      documents: true
    records: [component, api, system, domain, resource, document]
```

To show each repository's `README.md` as well, set `readmes: true` beside `documents`. The README appears first, and only for a catalog file that declares one component.

## Attach them to entities

Add a `documents` rule to each kind that has documentation. `id` gives the entity's ID, as in the kind's `map`. `document` gives the page, or `null` for a record that belongs to another kind.

```yaml
kinds:
  - name: Component
    # identityFrom, fields, sources and map as before
    documents:
    - from: git-files/document
      id: "'component:' + record.name"
      document: >-
        record.entityKind != 'component' ? null : {'path': record.path,
        'format': record.format, 'content': record.content, 'title':
        has(record.title) ? record.title : null, 'section': has(record.section)
        ? record.section : [], 'position': has(record.position) ?
        record.position : null, 'source': has(record.source) ? record.source :
        null}
```

For APIs, write the same rule on the `API` kind with `api` in place of `component`. The [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-docs) has both rules, two repositories and an access model.

If you use the [Backstage package](/packages/backstage/), skip these rules. The package shows API definitions already. From the 0.20 release of the package, set its `techdocs` parameter to the name of the deployment that catalogs your repositories to add their pages.

## See which decisions still hold

A decision’s status and date stand beside it in the page list, so a superseded one does not look current. They come from front matter with `status` and `date`, as [MADR](https://adr.github.io/madr/) writes it, from a line `* Status: accepted` under the title, or from the text under a heading **Status**. Without front matter, the status must start with a common word: accepted, approved, deprecated, draft, obsolete, proposed, rejected, replaced or superseded.

```yaml
---
status: superseded by [Queue refunds](0007-queue-refunds.md)
date: 2026-03-02
---
```

## Decide who can read them

A person who can view an entity can read its documents. For everyone else the entity's pages, search results and links are absent, and a direct address returns HTTP 404. To keep some pages for an entity's owners, put them in a second rule with `facet: details`. [Authentication and authorization](/operators/access/)

## Verify the result

1. Run `seikika validate`, then start the portal and select **Documentation**. Each documented entity is listed with its number of documents.
2. Open a page. Check its image, its links and its place in the page list.
3. Search for a word from the page. The result opens the section that contains it.
4. Sign in as someone who cannot view a restricted entity. Search for a word that only its pages contain. No result should appear.

If a page is missing, look for `documents.no-entity` or `documents.error` under **Operations**. The first means that `id` gave an ID the catalog does not have. The message names the record.

## Know the limits

- MkDocs plugins, themes, macros and snippets do not run. A page that needs one shows its source text.
- HTML inside a page keeps its text and loses its layout. Scripts, frames and styles are dropped.
- Every Markdown file in a decision folder shows, whatever its format. Images and links between files in a README do not work.
- Front matter shows above a page as text, numbers and lists. Nested values are left out.
- An image on another site shows as a link, so opening a page tells no other site who reads it.
- A page can have up to 1 MiB of text, an image 2 MiB and an API definition 3 MiB. The connector logs what it skips.
- Each portal process keeps the documents in memory.

[How documents are read, shown and searched](https://github.com/seikika/seikika/blob/main/docs/design/documents.md)
