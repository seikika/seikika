---
id: D01MAR2919BYY8VPKJKET18229F
decided: 2026-12-26T02:20:00Z
---

# Mermaid diagrams are drawn in a frame without an origin, by Mermaid's own library

## Context and Problem Statement

This is about the box, which shows documents. It was made in a coding session and awaits the owner's review
in the pull request. [Design](../design/documents.md)

**Problem.** The Mermaid add-on is the most downloaded TechDocs add-on for Backstage. A page that uses it
showed the diagram's source text in Seikika. Anyone who can push to a repository can write a diagram, and
Mermaid has had cross-site scripting flaws, so its output cannot be put in the portal's page.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What draws it? | Mermaid 13.0.0, embedded in the server and loaded only when a page has a diagram |
| Where? | In a frame that the browser gives no origin and no network (`/diagram`, `sandbox allow-scripts`, `default-src 'none'`). It cannot read the portal's pages, cookies or API |
| What comes back? | An SVG, shown as an image. A browser runs no script in an image and loads nothing from it |
| And if it fails? | The page shows the source text, which is always one click away |

**Permission.** Mermaid is [MIT licensed](https://github.com/mermaid-js/mermaid/blob/develop/LICENSE), which
allows shipping it in the binary. Its licence text stays in the embedded file. No service is called.

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| Mermaid in the portal's page with its `strict` setting | One flaw in its sanitizer would give a page's author every reader's session |
| Draw on the server | Mermaid measures text in a browser, so the server would need one |
| A diagram service, such as Kroki | It sends private documents to another service, or adds a second container |
| Leave the source text | The most used add-on would stay a reason to keep TechDocs |

## Consequences

**Cost.** The binary grows by about 3.6 MB, 2.7 MB of it for the file as it is and 0.9 MB for its compressed
form. A page without a diagram loads none of it.

## Confirmation

**Owner and reopening.** The portal maintainers own it, and update Mermaid with the other interface
dependencies. Reopen it when a diagram that TechDocs draws fails here, or when a browser gives a sandboxed
frame more than this relies on.
