---
id: D01MB4YQ3Y10T6MCGN50DF3PJBF
decided: 2026-12-31T02:30:00Z
---

# The published program serves an operator's own pages, and two more plugins get an equivalent

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request. [Design](../design/ui-bundles.md)

**Problem.** Fresh evaluators who compared Seikika with Backstage gave two gaps as reasons to stay with Backstage.
Own components needed a source build for each release, and none could be a page with its own address and menu
entry. `ui.bundles` was in the manifest's schema and had no effect.
[D01MAR58W2J9DMQ1Y4KE8GQ3B1B](D01MAR58W2J9DMQ1Y4KE8GQ3B1B.md) left eight widely used plugins without an equivalent,
to be reopened when an operator names one as a reason. Evaluators named the number.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| How does an own component reach the portal? | `ui.bundles` names built JavaScript in the portal's files or in a package. The server serves it from its own origin |
| What can it add? | Everything that a compiled component can, and pages with an address and a menu entry |
| Who may load it? | Signed-in readers |
| What about components compiled in? | They stay, for reports without a server |
| Is the contract final? | No, a preview. It can change in a minor release until the owner settles what 1.0 promises. A manifest that 0.20 accepted still loads |
| Cost insights | The package `cloud-costs`: a page by team and component, and a chart for a component's page. The operator's job writes the costs, as with the plugin |
| Explore | The package `links`: a page of tools from settings. Search and the pages by kind lead to the rest, as before |

**Still without an equivalent.** For GraphiQL, Shortcuts, Q&A, Entity feedback, Todo and Confluence search the
reasons of the earlier decision hold. Own pages change one thing: a company that needs one of them can now
write it as a page beside a [surface](../design/surfaces.md), without building Seikika. GraphiQL is the
exception, because the browser lets a page fetch from the portal only.

## Considered Options

**Alternatives.** An `<iframe>` for each page would isolate the code, and take away the portal's look, its
sign-in and the reader's place in the address. Loading a module from another host would let that host change what
runs as the reader. A plugin format with its own packaging would be one more thing to learn, where a package
already carries files with a pinned hash.

## Consequences

**Limits.** A bundle is trusted like the portal's own code. A saved report shows the standard view.

## Confirmation

**Evidence.** The tests and the browser check in [the design](../design/ui-bundles.md#7-evidence).

**Owner and reopening.** The portal maintainers own it. Reopen it when an operator needs a page from code that
they do not trust, or when one of the six plugins is a reason that someone gives for not choosing Seikika.
