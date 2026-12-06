---
date: 2026-12-03
pr: 353
commit: faf284810e
---

# Page specs and display expressions

[entity-pages.md](../design/entity-pages.md) §7 step 4. A kind's `display.page` now patches a
template's sections by id, and the `table` and `note` blocks read CEL display expressions over
`entity`, `view` and `row`, with `num`, `source` and `standing`. The `improve` and `map` templates
ship as YAML next to `guide`.

**Fixtures.** `crates/seikika-model/tests/display_keys.rs` resolves a page that adds, moves and
removes sections and checks the origin each change records. Twelve invalid cases in the model
crate's misconfigured-manifest corpus cover an unknown template, `after` target, removed section and
block, a block with two keys, a CEL syntax error, an unknown variable, `row` outside a table, an
undeclared field (in a page and in a tier 1 `about`), a table missing its parts and a literal `when`.
`crates/seikika-api/src/view/expressions.rs` tests a table's filter, sort, limit and links, a `when`
that hides, and an error kept to its block. `crates/seikika-cli/tests/display.rs` previews a
Repository with a new section as JSON, Markdown and HTML.

**On Seikika for Seikika.** The Crate kind adds *Where is the code hardest to change?* after
*How do I get it to good?*. `seikika display preview Crate --entity crate:seikika-derive --portal
.seikika --fixtures` printed that section with five functions, most complex first, and
`Pipeline::run` linked to `crates/seikika-derive/src/lib.rs#L185`. The live report evaluated
it for all 21 crates with no block errors. The Storybook probe passed the guide, improve and map
stories at both widths in light and dark, after one fix: `main-side` now stacks below 720 px,
because the map template's standings column was squeezed on phones.

**Found while wiring it up.** The ratchet flagged the first Markdown renderer and the page validator
as too long and too complex for `maintainer-crate`. Both are now one small function per block or
check. The local review found that a `sort` mixing numbers and text could make Rust's `sort_by`
panic (the order was not total), that `row` passed validation outside a table, that `when: false`
was ignored, and that the report's `view` variable lacked keys REST and MCP had. Each is fixed and
covered by a test or an invalid case.
