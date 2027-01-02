# Documentation, API definitions and search

*Status:* Built (D01MANV7038F095X46PTNC0SZRP). *About:* the box, which carries, remembers and shows
documents. Reading them is a fitting: the git-files connector. *Layer:* operators declare documents;
users and their agents read them.

An existing Backstage TechDocs folder and an OpenAPI file show in the portal, beside the entity
they describe, and can be searched. A reader finds only what they may open.
[`examples/backstage-docs`](../../examples/backstage-docs/README.md) runs offline.

## 1. The rule

```yaml
kinds:
  - name: Component
    documents:
    - from: git-files/document
      id: "'component:' + record.name"
      document: "{'path': record.path, 'format': record.format, 'content': record.content}"
      facet: details # optional
```

| Property | Meaning |
|---|---|
| `from` | `<connector>/<record kind>`, or `*/<record kind>` for every connector that sends it. Unlike a `map` rule's, a wildcard that matches no connector is valid, so a package can offer documents a portal does not collect |
| `id` | CEL giving the entity's id |
| `document` | CEL giving `null`, or a map: `path`, `format` (`markdown`, `openapi`, `text`, `image`), `content`, and optionally `title`, `section`, `position`, `source` |
| `facet` | Who may read it, as for a field: anyone who may view the entity, or its owners, or portal admins |

A record that gives no valid document, names no entity or repeats a path becomes a diagnostic
(`documents.error`, `documents.no-entity`, `documents.duplicate`) on `/ops`, once per rule and
problem. The other documents are still served.

Front matter shows above a Markdown page: its strings, numbers and lists of them, at most 20, with links. `title` names
the page. A `status` and a `date` also stand beside the page in the list, so that a superseded decision is seen before
it is opened. Without front matter, they come from a line `* Status: accepted` at the top or the first line under a
heading `Status`, if that starts with a word that decisions use.

## 2. Where documents come from

| Source | Reads | Leaves out |
|---|---|---|
| git-files with `documents: true` | The folder a `backstage.io/techdocs-ref: dir:…` names: `mkdocs.yml` with its `nav` and `docs_dir`, every Markdown page and image. An API's `spec.definition`, inline or as `$text`. The Markdown in the folder a `backstage.io/adr-location` names, as the section Decisions. With `readmes: true`, the `README.md` beside a file that declares one component | `url:` references, `techdocs-entity`, MkDocs plugins, snippets, macros and themes |
| [`builtin:workspace`](../reference/workspace-connector.md) with `documents: true` on a files job | The text of each Markdown file the job lists, with its folder, for a portal over one repository. Seikika's own portal reads its handbook this way | Images, a `mkdocs.yml` and its `nav` |
| The Backstage package | Each API's definition as Backstage's catalog serves it. TechDocs from git-files, for the deployment the `techdocs` parameter names | Pages TechDocs built and stored |

No existing tool covers the first row: `techdocs-cli` builds HTML with MkDocs, and its output is
what §4 avoids. A path that leaves the repository or enters `.git`, through `..` or a symbolic
link, is not read, and no address in a catalog file is fetched. A failed GitHub read fails the sync, because a
shorter list would look like deleted pages.

## 3. API

| Endpoint | Returns |
|---|---|
| `GET /v1/docs` | Entities with documents the caller may read |
| `GET /v1/entities/{id}/docs` | The entity's navigation |
| `GET /v1/entities/{id}/docs/{path}` | A page as a tree of nodes, an API's operations, or text |
| `GET /v1/entities/{id}/docs/{path}?operation=GET /pets` | One operation, its schemas resolved |
| `GET /v1/search?q=&type=&kind=&entity=&limit=` | Entities, pages and operations, best first, with excerpts |

A hidden document answers 404, as one that does not exist. Responses are `private, no-store`.

## 4. Untrusted content

Anyone who can push to a repository can write a page. So:

| Threat | Rule | Test |
|---|---|---|
| Script in a page or an API description | The server sends nodes, never HTML. [`document-nodes.ts`](../../npm/ui/src/document-nodes.ts) builds a fixed set of elements | [`hostile-page.md`](../../scripts/fixtures/hostile-page.md) in a browser |
| `javascript:` and similar links | `http`, `https`, `mailto` or a page of this entity; checked on both sides | `only_web_and_mail_addresses_and_known_files_are_kept` |
| Script in a Mermaid diagram | Mermaid runs in an opaque frame with local scripts by default ([`/diagram`](../../npm/ui/src/diagram-frame.js)), and its SVG shows as an image, in which a browser runs nothing (D01MAR2919BYY8VPKJKET18229F) | [`hostile-diagrams.md`](../../scripts/fixtures/hostile-diagrams.md) in the same browser run |
| Tracking the reader | Images on other hosts become links; local images are `data:` addresses | The browser run fails on any request to another host |
| Posing as the portal | No forms, styles or frames; heading anchors get a `doc-` prefix | The same browser run |
| Exhausting the server | Bounds on nesting, schema depth and expansion, text repeated through references, titles, file size, page images and query length | `hostile_nesting_and_size_stay_bounded`, `hostile_definitions_stay_bounded`, `a_long_text_cannot_be_multiplied_by_references` |

An operator can [build with a mirror or jsDelivr](../../npm/ui/README.md) for the pinned Mermaid
script. The sandbox still blocks document requests. The [delivery check](../../npm/report-ui/scripts/portal-bundle.mjs)
covers this exception and its failure modes (D01MB9TVQNNVDNHFQYKT9RWQF4S).

## 5. Search

Pages are split at their headings, so a result opens the section that matched. A search scans the
snapshot's entries, keeps those of entities and facets the caller may see, then weighs terms by how
rare they are among what is left (BM25). A hidden page therefore changes no rank, count or excerpt;
`hidden_matches_do_not_change_what_others_see_in_search` compares two portals that differ only in
hidden pages.

Unchanged documents keep their parsed entries from one snapshot to the next. Numbers for
Backstage's own documentation are in the
[research log](../research-log/2026-12-25-backstage-techdocs-in-a-portal.md).

## 6. Limits

- Documents live in each replica's memory. Budget several times their size.
- AsyncAPI, GraphQL and gRPC definitions show as text.
- HTML in a page keeps its text and loses its layout, embedded video included.
- An entity's **Refresh** does not re-read its documents; the connector's next sync does.
- A parent portal does not show its children's documents, and MCP has no documentation tool yet.
- Every Markdown file in a decision folder shows, whatever its format. Links and images inside a README or a
  decision record do not resolve.
- Docusaurus admonitions (`:::note`) show as written, as they do under MkDocs.

## Sources

- Backstage `v1.57`: [TechDocs](https://backstage.io/docs/features/techdocs/),
  [well-known annotations](https://backstage.io/docs/features/software-catalog/well-known-annotations),
  [descriptor substitutions](https://backstage.io/docs/features/software-catalog/descriptor-format).
- [MkDocs configuration](https://www.mkdocs.org/user-guide/configuration/) for `nav` and `docs_dir`.
- [OpenAPI 3.1](https://spec.openapis.org/oas/v3.1.0) and
  [Swagger 2.0](https://spec.openapis.org/oas/v2.0).
