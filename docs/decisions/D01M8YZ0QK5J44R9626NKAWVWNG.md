---
id: D01M8YZ0QK5J44R9626NKAWVWNG
decided: 2026-12-03T23:59:00Z
---

# Version 2 extension pages arrange the host's sections through native slots, and eject is a display subcommand

## Context and Problem Statement

This refines tier 3 of [entity pages built from one view model](./D01M8YT5VTWYKZC6QMYJVC8XTW3.md).

**Problem.** The design sketched a version 2 page as a Vue component of `SkBlock`s, written by
`seikika ui eject`, with each block exposing a `text` function for agents. Three things stand in the
way. An extension mounts into its own shadow root, often with its own copy of its framework, so it
cannot render the host's Vue block components or receive their styles. The Rust core, which writes
MCP's Markdown, cannot run an extension's JavaScript. And `seikika display` already groups the
commands that show how a kind's page is built.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| How does a page use the host's blocks? | It renders one native `<slot name="id">` per section of the kind's resolved page (`props.sections`). The host draws each section, with its blocks, into its slot. A page may move slots, wrap them in its own elements and add components between them, but keeps every one; a section is left out with the kind's `hide` key. If its slots are not exactly the page's sections, one each, the host warns and draws the standard page, as version 1 does for an incomplete layout |
| Can a kind have a page and a v1 layout? | No. Both own the entity body, so two such declarations for one kind conflict and both are ignored |
| How is a block placed? | By its namespaced `id`, as a one-key block in a page spec: `{acme/function-treemap: params}`. A block may name one `kind`. The host mounts it in a shadow root with the YAML parameters, `${…}` already filled in by the core, and the entity's fields and view facts |
| What does `requires` do? | Lists `fields.<name>` paths the block needs; the host leaves the block out of an entity that lacks one. `seikika validate` does not read extension modules, so it cannot reject a misplaced block yet |
| How do agents read an extension block? | Through its `text` parameter, which the core evaluates like any `${…}` template; MCP's Markdown shows it in the block's place. There is no `text` function |
| Where is eject? | `seikika display eject KIND` prints the resolved page as a Vue single-file component with one slot per section, in order. Unchanged, it draws the same page |

The contract is in `npm/report-ui/src/extensions/contract.ts`, and the working example is
[catalog-ui-extensions](../../examples/catalog-ui-extensions/README.md).
