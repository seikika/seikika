---
date: 2026-12-25
---

# Backstage's own TechDocs folder in a Seikika portal

Backstage's repository is itself a catalog entry with `backstage.io/techdocs-ref: dir:.`, an
`mkdocs.yml` with a `nav`, and 779 Markdown files under `docs`. I read it unchanged, at
`backstage/backstage` `7506439`, through `seikika-connector-git-files` with `documents: true`
into a copy of [`examples/backstage-docs`](../../examples/backstage-docs/README.md) with OpenFGA.

The portal listed all 779 in the order of the `nav`, and the browser showed its first page with
its local images. The page's embedded YouTube frame was left out. Every one of the 779 pages
answered 200.

Release build without link-time optimization, one 4 vCPU cloud container, memory store, one
request at a time, one run:

| Measure | Result |
| --- | --- |
| Markdown read | 22.6 MB, mostly changelogs |
| Server start to pages readable | 0.7 s |
| Page read, median and slowest of 779 | 1.5 ms, 103 ms (a release changelog) |
| Search over all pages, three queries | 40 to 60 ms |
| First search, when nothing had split the pages yet | 2.4 s |
| Server memory with pages, and with search entries | 465 MB, 591 MB |

The server now splits new pages right after it publishes them, so a search waits only if it
arrives within those seconds.

What it did not show: Docusaurus admonitions (`:::note`) appear as written. Backstage publishes
these pages with Docusaurus, and MkDocs does not read that syntax either. I did not compare each
page with TechDocs' output.

The hostile page in `scripts/fixtures/hostile-page.md` ran nothing, loaded nothing from another
host and left one address, the tracker's, as a link (`scripts/docs-acceptance.sh`, Chromium).
