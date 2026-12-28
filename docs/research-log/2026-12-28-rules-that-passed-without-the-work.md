---
date: 2026-12-28
---

# Rules that passed without the work

Committed reviews of our scorecards named rules that a repository can pass without doing the
work. We tightened eight and scored this repository again. This is about the box: it is
Seikika for Seikika, in the maintainer SDLC.

| Rule | Used to pass | Passes now |
|---|---|---|
| `cites-sources` | A `## Sources` heading with nothing under it | The section names a source: a link, a path in backticks, or an entry with a number or year |
| `described` (docs pages, schemas, npm manifests) | A one-letter description | At least 20 characters, the limit skills already had |
| `links-resolve` (docs pages) | A link to a draft, or to the old address of a page with its own `slug:` | A link to an address that is published |
| `says-how-to-check` | A sentence that mentions Python | A command in backticks or a code block |
| `cites-the-design` | Any text with `docs/` in it, such as a Grafana address, or a study arm called `d1` | A document under `docs/` that exists, or a recorded decision |
| `every-stage-built` | A stage marked built that lists open gaps | Built, with no open gap |

## What it showed here

- No design doc, page, schema or manifest failed.
- Eight write-ups had passed by accident. Three hid their command in prose or had none, and five
  named no design. They now say it. The notes in finished studies are marked as added afterwards.
- Two write-ups that do name a script passed for the first time.
- The maintainer layer already failed `every-stage-built` on two stages. A third now shows:
  *verify* is marked built and lists a missing acceptance script for M6. The baseline records it.
- The review of `maintainer-site` quotes the old rule, so `quotes-hold` fails until that review is
  redone. The baseline records that too.

## Evidence

- `seikika test .seikika`: 361 passed. The boundary cases score 20 and 19 characters.
- `cargo test -p seikika-maintainer-facts`: 75 passed. Nine deliberate breaks of the new code each fail a
  test. One of them, reading the whole line in place of the code in it, went unnoticed at first, and
  a case was added for it.

## Limits

These rules see that something is there. Whether a source supports the claim, a command checks the
example or a description helps a reader stays with the reviews.
