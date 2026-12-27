---
id: D01MATS2NYFCHPM0EMMPC1A7NGC
decided: 2026-12-27T03:36:00Z
---

# A portal places sections on any kind's page, and a component there reads as the reader

## Context and Problem Statement

This is operator and user work, top-down, about the box: entity pages and what a team adds to them. It adds to
[D01M8YZ0QK5J44R9626NKAWVWNG](D01M8YZ0QK5J44R9626NKAWVWNG.md). It was decided in a coding session and awaits the
owner's review in the pull request.

**Problem.** A fresh agent rebuilt a Backstage plugin that asks people for feedback on a component, with only the
guides. The card could not be placed. A page's sections are set where the kind is defined, and the Backstage package
defines `Component`. Three smaller things were missing: the card had no signed-in way to ask its backend, it could not
leave the page when there was nothing to show, and the backend could not tell an owner from anyone else.

## Decision Outcome

**Decision.**

1. `display.pages.KIND.sections` in the portal's own manifest patches the page of any kind, after the kind's own
   `display.page`. Only the viewing portal can write it. A kind that the portal lacks is an error.
2. A version 2 component receives `fetch`, which asks the portal's own origin as the reader and refuses any other
   address. It is absent in a report file, which has no portal. A block also receives `hide`, which takes it off the
   page, and its section with it when that holds nothing else.
3. `GET /v1/entities/{id}` says in `caller.seesOwnerFacet` whether the caller may see what is kept for owners.
4. A surface gets `seikika-scope` when the caller's token is limited, such as `read`. Whether such a caller may change
   data that the surface keeps is the surface's choice, as it was.
5. A surface may set `maxRequestMiB`, from 1 to 64. It stays 1 otherwise, because the server holds a request in memory.
   A second trial needed it for coverage reports.

A component is the operator's code, built into the portal. `fetch` gives it nothing that code on the page could not
already ask for. It saves each author the sign-in of every mode.

## Considered Options

**Alternatives.** Letting an operator redefine a packaged kind would copy the package into the portal. A
`kindExtensions` page would let every package shape the pages of others, which entity-pages.md §8.2 rules out. A
`requires` field covers a missing fact, and not an answer that only the backend has.

## Confirmation

**Evidence.** `examples/catalog-ui-extensions` places a block on a page this way, and Chromium sees it for one reader
and not for another. The other tests are in `display_keys.rs`, `proxy.rs` and `authz.rs`.
[The trial](../research-log/2026-12-27-a-second-look-at-what-backstage-plugins-read-and-rebuilding-one.md)

**Reopen** when two teams in one portal need to place sections on one kind without a shared manifest.
