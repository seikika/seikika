---
date: 2026-12-31
---

# Own pages with the published program

**Result.** A portal can add pages and components from its own files, without a build of Seikika. Two fresh agents
who had only the guides and the programs each finished a page. The equivalents of Backstage's 32 most downloaded
plugins go from 24 to 26, with a package for costs and one for a page of links. Six plugins have none.

## Tried in Chromium

`mise run acceptance:ui-bundles` serves `examples/portal-pages` and reads it: menu entries, the choice kept in the
address across a reload, a block on a component's page, a phone's width, axe's checks for WCAG 2 A and AA, a saved
edit that shows after a reload, a block that a framework draws late, and a module with a syntax error that stops no
other. A caller who is not signed in gets no file.

The module of `examples/catalog-ui-extensions`, built once with React, Svelte and Vue, also loaded from a portal's
files and drew its fields and layout. `npm/report-ui/scripts/catalog-extensions.mjs` still passes with the
same module compiled in.

## Two fresh agents

Both were told to use only the guides and the programs. Neither read the source.

| Task | Result |
|---|---|
| A page with each team's components, a phone number from the settings, and a choice of team that a link keeps | Worked on the first version. No style sheet needed in light or dark |
| Move a Backstage plugin in React and TypeScript: a full page and an entity card | The page worked on the first build, the card on the second |

What they met, and what changed:

- React draws a moment after `mount` returns, so the card counted as empty and left its heading over an empty box.
  A block may now be drawn within a second, and one that stays empty or fails takes its heading along.
- The guide named the field for the next part of a list wrongly. The costs page had the same fault, so a catalog
  of more than 1,000 components would have lost the rest. Both use `next_cursor` now.
- They guessed the type of `query`, that `setQuery` replaces everything, which elements get the portal's look, and
  that an owner is a full entity ID. The guide says each.
- The types needed a source checkout. They are one file, which the guide now downloads.
- The guide said that release 0.21 lacks this, and the program tried calls itself 0.20.0 because it was built from
  main. That is an effect of the trial.

## A hostile page

A bundle written to misbehave ran in Chromium on a portal of the published program, with an administrator signed in.

| It tried | Result |
|---|---|
| `fetch`, a beacon, an image and a frame of another site; an inline script | Blocked by the page's security policy |
| A form to another site | Reached it at first. The policy now has `form-action 'self'`, which blocks it |
| A new window and a link to another site | Reached the other site |
| Loading on the home page, the catalog, scorecards and operations | Not loaded. All bundles load on the first entity page or own page |
| Reading who is signed in | Answered as the administrator |
| Asking the server for files beside the bundle: `..`, encoded dots and slashes, an absolute path, another version | 404 each |
| A signed-out request for the module, on a portal with sign-in | 401 |

What changed:

- The design and the guide had said that a page's requests go to the portal only. They now say what the policy does
  not stop, and that a bundle runs for administrators and approvers too.
- A package could name a directory outside itself, or a hidden one. Such a page is now left out, with a warning.
- A local portal opened with `?as=alice` could not load its own pages, because the browser asks for a module without
  that name. The earlier browser test had sent a header that a browser does not. It now opens the address as the
  guide says.

## Not shown

The costs page has only read made-up numbers, from a file and from fixtures. No bill of a cloud was read. Two agents
are not a study: they show that the guide can be followed, and not how many people would manage it.
