# Three ways to read a catalog

*Status: Reviewed artboards and selected design.*

These artboards compare two jobs for the portal that displays catalog evidence. An operator needs to know which kinds can connect and how many targets each source permits. A developer starting at a particular service needs to find its actual owner and continue from that team. Each board puts the schema above the entity view. All three use the same illustrative catalog and Seikika's Calibration palette.

| Design | Read the model | Follow an entity | Where the layout loses information or costs effort |
| --- | --- | --- | --- |
| [Whole-model canvas](overview.svg) | Trace Deployment → Service → Team → Cost center in a single frame. Inspect the verb and allowed targets on each arrow. | Follow Checkout API → Platform → Engineering with the other branches still visible. | Disconnected clusters compete for space. A hub or a long label changes where nearby edges can fit. A wide canvas needs a second interaction model for small screens and keyboard access. |
| [Focused neighborhood](focus.svg) | Choose Service in the kind index. Read incoming declarations on one side and possible outgoing targets on the other. Pivot to Team to see the next declaration. | Open Checkout API's connections. Read “ownedBy → Platform” and focus Platform. Browser Back restores Checkout API. Open either record for its full details. | The second hop costs a pivot. Readers need an index to reach disconnected kinds, a record link distinct from changing focus, and a count when a hub is clipped. |
| [Relationship ledger](ledger.svg) | Scan the source, verb, target and multiplicity columns. Repeated targets and differences in allowed counts line up. | Find an incoming edge or follow a linked target. Read the endpoint names aloud in their displayed order. | A chain requires mentally joining the target of one row to the source of another. An isolated kind needs a separate index. |

![Whole-model schema and entity canvases](overview.svg)

![Focused schema and entity neighborhoods](focus.svg)

![Schema and entity relationship ledgers](ledger.svg)

The focused direction also has two narrow-screen states. The left screen shows the kind index before selection. The right screen shows the result of following Checkout API’s owner and the route back.

![Two narrow-screen states for kind discovery and a second entity hop](focus-navigation.svg)

## Choice

Use the focused neighborhood for following a relationship. Pair it with a complete, searchable kind index for schema discovery. A focus on Service answers both direction questions with one consistent reading order. Selecting Team reveals its next hop. Readers with touch, keyboard or a screen reader need the same source, verb and target as linked text in document order. Stacking those groups on narrow screens preserves meaning without requiring a drag gesture. A list of declarations provides the overview for model readers who need to scan beyond one kind.

The choice is a design hypothesis. The drawings illustrate the tasks with five kinds and four declarations. Eight visible runbooks exercise the dense `uses` relation. They do not measure performance, validate a particular renderer, or establish that people can find the entry points in a working portal. Use the rendered review to test discovery, direction, focus and return on two actual portal datasets. Check a kind with no edges, a hub with overflow, and a cycle. Check an older snapshot with missing declarations separately from a defined kind with no declared relations.

The artboards distinguish an operator's declaration of **up to one** or **many allowed** targets per source from an observed peer count for a particular record. Visibility, missing observations, aliased entities, custom relation labels and publication scope all affect what a reader can conclude from the second view. Use the same visible, source-qualified evidence as entity detail.

## Independent design review

Two reviewers inspected the rendered alternatives. Both found the original whole-model ownership edge ambiguous. The revised arrow runs directly from Service to Team, clear of the incoming deployment edge. They also found that the focused board hid its index and record actions in explanatory text. It now shows the kind selector, distinct record and list controls, navigable peer titles, and a relation with eight visible targets. The additional narrow-screen frame makes the return journey explicit. A reviewer rechecked all four revised images and confirmed the index, direction, clipping, complete-list path and return action are visible. These are critiques of the proposed layouts. The application audit tests their implementation.

## Sources

- [Seikika relationship exploration](../relational-exploration.md)
- [Seikika design tokens](../../../npm/design/tokens/seikika.tokens.json)
- [Port blueprint relations](https://docs.port.io/context-lake/data-model/setup-blueprint/relate-blueprints/)
- [pgAdmin ERD Tool](https://www.pgadmin.org/docs/pgadmin4/latest/erd_tool.html)
