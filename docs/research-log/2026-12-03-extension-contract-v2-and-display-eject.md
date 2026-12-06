---
date: 2026-12-03
pr: 354
commit: 52b50aa2d1
---

# Extension contract v2 and display eject

[entity-pages.md](../design/entity-pages.md) §7 step 5 (D01M8YZ0QK5J44R9626NKAWVWNG). Version 2 of
the catalog extension contract adds a `block`, which a page spec places by its namespaced id, and a
`page`, which arranges a kind's sections through one native slot each while the host still draws
them. `seikika display eject KIND` prints the resolved page as a Vue component with those slots.

**Example, run in a built report.** `examples/catalog-ui-extensions/check.sh` passed. Its
GitHubApp fixture places `example/permission-list` (React) in a new *permissions* section, with a
`text` of `${entity.slug} asks for these permissions.`, and registers `example/app-page` (Vue), which
puts the sections in two columns. `catalog-extensions.mjs` opened `githubapp:renovate` and found the
block's evaluated text and its five permissions, each section in the slot of its own id, and no
section left unplaced. The registry tests cover a v2 block and page, and a page and a v1 layout on
one kind, which drop each other.

**Ejected page.** `seikika display eject Crate --portal .seikika` printed eight slots, from *what*
to *fields*. The output is committed as the `EntityEjected` story; a CLI test keeps the file equal
to what `eject` prints, and the Storybook probe found each of the crate's sections assigned to its
own slot, in order, at both widths in light and dark. Another CLI test ejects a Repository page with
a section added by `after` and one hidden, and checks the slots follow the resolved page.

**Text form.** `display preview -o md` and MCP `entity_view` print an extension block's `text`
parameter, evaluated by the core, in the block's place. A block without one appears as a
placeholder that names it.

**Found while wiring it up.** The example check failed before any v2 code ran: since the guide
template branch, the entity view read the registry through a helper that asks for the lazy module,
so a catalog listing loaded the detail components. CI does not run that check. The view now reads
the registry without asking, and the fix was merged forward from the guide template branch.
