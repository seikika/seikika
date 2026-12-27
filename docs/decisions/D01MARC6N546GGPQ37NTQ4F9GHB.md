---
id: D01MARC6N546GGPQ37NTQ4F9GHB
decided: 2026-12-26T05:12:00Z
---

# Pictures that explain Seikika are components fed from the code and the guides

## Context and Problem Statement

This serves maintainers and operators, and is about the box. The owner asked for visuals that last, "long lived
components, not just a one off". Made in a coding session, it awaits the owner's review in the pull request.
[Explainers](../design/frontend.md#explainers)

**Problem.** Maintainers have no picture of what the core holds and what is built on it. Operators have a
migration guide and no picture of the whole move. A drawing made once goes wrong with the next crate, and nobody sees it.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where are the drawings? | Three components in `@seikika/ui` that know nothing about Seikika: `FlowMap`, `StepPlayer` and `LayerMap`. The docs site has the pages |
| What is the core? | The crates that `seikika-cli` links. It is computed from Cargo, not listed |
| Who says what a part does? | `npm/site/src/data/architecture.json`, because a capability spans crates, packages and guides and none of them owns the sentence. The site build fails on code without a part, a connector or surface inside the core, and a path that is gone |
| Where do the operator's answers come from? | The migration guide's own table and step headings, read at build time |
| Are the numbers committed? | No. They are measured at each build, so Rust changes make no file stale |

## Consequences

**What it showed.** The core is not small. It has about 121,000 lines of Rust, against about 24,000 in the connectors
and surfaces. It also knows some products by name, such as GitHub, GitLab, Kubernetes and the secret stores. The page says
so, and lists them with their sizes, instead of drawing the core smaller than it is.

## Considered Options

**Alternatives.** Images or a slide deck would need a person to notice each change. Mermaid in Markdown cannot show steps or
answer a choice, and nothing checks its names. A diagram generated only from the crate graph would be true and explain nothing.

## Confirmation

**Reopen when** readers misread a picture, a second place needs the same sentences, or the core is split so that the crates
the CLI links no longer describe it.
