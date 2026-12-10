# Two questions for the catalog

*Status: Implemented and reviewed in the shared report UI.*

An operator asks “What can an installation connect to?” A maintainer asks “Which action does this workflow use?” Both can use arrows. The schema states how many targets are permitted per source. The record view shows visible observations and links to the particular records. Seikika should give each question its own address and entry point in the shared report UI.

This design concerns the portal, the box that carries and displays evidence. A file-based report and a signed-in portal can both render these views from the report already in memory.

## Decisions in priority order

| Priority and reader | Entry and outcome | Evidence behind the choice | What would falsify it |
| --- | --- | --- | --- |
| First · operator learning a portal | From Catalog, open the schema map. Find a kind, inspect its incoming and outgoing declarations, read the maximum targets per source, and follow a related kind. Include disconnected kinds. Offer a whole-model index for scanning. | pgAdmin can start with a selected table. Port and GraphDB distinguish the model from the records. A relation can be valid before either endpoint has an instance. | A reader infers a required minimum from “up to one” or needs populated records to find a definition. |
| First · developer investigating ownership or dependencies | From an entity, open its connections. See one hop with directions and relationship names. Follow a peer, open its actual record or use browser Back. | OpsLevel presents dependencies from either end. Bloom and Cortex bound expansion. In the shipped Seikika fixture one record has 79 incident entries. | A reader reverses a dependency, needs to remember a machine ID to pivot, or interprets unpublished relationships as zero. |
| First · readers using assistive technology, touch or narrow screens | Keep the same named endpoints in native link order. Stack the directions on a phone, preserve visible focus, label controls, and bound lengthy lists with attainable remaining results. | Diagram editors can ask readers to pan, drag or hover. The focused artboard works without spatial input. | A task requires dragging or color identification, scrolls the page sideways at 390 px, or hides a peer permanently. |
| First · operator with multiple sources | Keep definitions attributable to the publishing portal. Use the snapshot's visible identifiers and honor relation display labels. An omitted declaration map supports an “unpublished” or “no declarations shown” state. | Databricks documents visibility-dependent lineage. Seikika permits different definitions of the same kind across publications. | The graph combines conflicting declarations, links to an absent peer or invents a target from a field name. |
| Later · advanced analyst | Consider cross-entity pathfinding, saved diagrams, spatial editing and a freely navigable system-wide canvas after observing actual multi-hop investigations. | Bloom, DataHub and modeling tools demonstrate these features in investigation, summarization and collaborative authoring respectively. They add state, cost and different editing expectations. | Repeated sessions require enumerating distant paths, comparing two whole models, or resuming a hand-arranged investigation. |

## Selection and plan

The [three rendered alternatives](README.md) use the same catalog. The focused neighborhood earned the recommendation because it answers the two direction questions in one reading order, preserves a stable focal point and can become a vertical document on a phone. The ledger contributes a scannable schema overview. The whole-model canvas shows the two-hop route most directly, at the cost of accommodating long labels and multiple clusters simultaneously.

Implement the bounded graph with Vue, CSS connectors and semantic HTML. Select Vue Flow with a layered layout for a future freeform canvas if a reader study justifies panning, zooming and arbitrary placement. A high-quality library for this product must support deterministic placement, custom readable labels, keyboard-equivalent actions, theme tokens, reversible navigation and an offline bundle. Benchmark representative hubs on the target browser before adopting renderer throughput claims. [Framework comparison](libraries.md)

1. Read definitions from the active publication and observations from the projected report. Keep identifiers, direction and display labels distinct.
2. Expose a schema overview and selected-kind focus from the catalog, then a one-hop record view from entity detail. Use existing route families so links survive offline export, refresh and history navigation.
3. Use the reference portal for declared multiplicity and OpenFGA for a known workflow-to-action round trip. Exercise legacy, empty, self-referential, high-degree and scope cases. Run the design-audit walkthrough and record findings independently.
4. Judge the change on correct answers, accidental reversals, recovery from a pivot and behavior on keyboard and mobile. Real-reader success rates remain open until an operator and maintainer cohort performs these tasks.

[Database tools](schema.md) · [Knowledge graphs and contacts](entities.md) · [Developer portals and lineage](catalogs.md) · [Design audit](../../../plugins/seikika-operator/skills/design-audit/SKILL.md)

## Sources

- [Competitive research and validation](review.md) · [Rendered design audit](../../audits/catalog-maps-2026-12-10.md)
