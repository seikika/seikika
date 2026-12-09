/**
 * The built-in blocks. Each names the component that draws it and a `requires` test: a block whose
 * data the entity lacks is left out, and so is a section left empty (entity-pages.md principle 6).
 */
import type { Component } from "vue";
import { safeWebHref } from "@seikika/ui/entity";
import { hasEntityContext } from "../lib/entity-context";
import { kindDisplay } from "../lib/kind-display";
import { blockLabels, relationLabel, type RelationLabels } from "../lib/relation-labels";
import type { ReportEntity } from "../types";
import { aboutOf } from "./about";
import { definitionOf } from "./definition";
import { hasOwn } from "./own/own";
import type { BlockContext } from "./types";
import AboutBlock from "./blocks/AboutBlock.vue";
import ActionsBlock from "./blocks/ActionsBlock.vue";
import ContextBlock from "./blocks/ContextBlock.vue";
import FacetBlock from "./blocks/FacetBlock.vue";
import FactsBlock from "./blocks/FactsBlock.vue";
import FindingsBlock from "./blocks/FindingsBlock.vue";
import FieldsBlock from "./blocks/FieldsBlock.vue";
import LocationBlock from "./blocks/LocationBlock.vue";
import NamespacesBlock from "./blocks/NamespacesBlock.vue";
import NextStepsBlock from "./blocks/NextStepsBlock.vue";
import NoteBlock from "./blocks/NoteBlock.vue";
import OwnBlock from "./blocks/OwnBlock.vue";
import RelationsBlock from "./blocks/RelationsBlock.vue";
import SourcesBlock from "./blocks/SourcesBlock.vue";
import StandingsBlock from "./blocks/StandingsBlock.vue";
import TableBlock from "./blocks/TableBlock.vue";
import TermNoteBlock from "./blocks/TermNoteBlock.vue";

export interface BlockDef {
  component: Component;
  /** Whether the entity has what the block shows, given the block's parameters. */
  requires: (c: BlockContext, params: Record<string, unknown>) => boolean;
}

const details = (c: BlockContext) => [c.data.entities?.[c.id], ...(c.data.entityObservations?.[c.id] ?? []).map(o => o.detail)];
const hasRelations = (d: ReportEntity | undefined, labels: RelationLabels | undefined) =>
  d?.relations?.in?.some(({ relation }) => relationLabel({ direction: "incoming", relation }, labels) !== false)
  || d?.relations?.out?.some(({ relation }) => relationLabel({ direction: "outgoing", relation }, labels) !== false);
const scored = (c: BlockContext) => Object.keys(c.data.scores).some(name => c.data.scores[name]?.[c.id]);
const view = (c: BlockContext) => c.data.views?.[c.id];
const pathOf = (c: BlockContext) => c.data.entities?.[c.id]?.fields?.path ?? c.data.entityOverview?.[c.id]?.path;
const steps = (c: BlockContext) => Object.values(c.data.views?.[c.id]?.next ?? {}).some(n => n.state === "blocked" || n.state === "unrun");

export const builtinBlocks: Record<string, BlockDef> = {
  // A reserved kind's own content: its view's body, or what it holds (reserved-kinds.md §5).
  own: { component: OwnBlock, requires: c => !c.data.publicCatalog && hasOwn(c) },
  // A scorecard or rule entity describes itself here, so the about block shows even where its kind has no text.
  about: { component: AboutBlock, requires: (c, p) => Boolean(aboutOf(c, p).text) || Boolean(definitionOf(c)) },
  facts: { component: FactsBlock, requires: c => kindDisplay(c.data, c.kind).facts.length > 0 },
  standings: { component: StandingsBlock, requires: c => !c.data.publicCatalog && scored(c) },
  "next-steps": { component: NextStepsBlock, requires: c => !c.data.publicCatalog && steps(c) },
  relations: { component: RelationsBlock, requires: (c, p) => c.relationships
    ? c.relationships.some(entry => entry.groups.some(group => !group.single))
    : details(c).some(d => hasRelations(d, blockLabels(p))) },
  context: { component: ContextBlock, requires: c => hasEntityContext(c.data, c.id) },
  // Nothing to say where it lives leaves the section out, rather than telling a reader how an operator would fix it.
  location: { component: LocationBlock, requires: c => Boolean(safeWebHref(view(c)?.location?.url)) || typeof pathOf(c) === "string" },
  actions: { component: ActionsBlock, requires: c => Boolean(c.data.actions?.some(a => a.entities.includes(c.id))) },
  table: { component: TableBlock, requires: (_, p) => Array.isArray(p.rows) },
  note: { component: NoteBlock, requires: (_, p) => typeof p.text === "string" && p.text.trim() !== "" },
  // Federation blocks (entity-pages.md §8): each reads a v2 view key, so a lone portal's page leaves them out.
  "term-note": { component: TermNoteBlock, requires: c => Boolean(view(c)?.term) && view(c)?.term?.meaning !== "unique" },
  namespaces: { component: NamespacesBlock, requires: c => Boolean(view(c)?.namespaces?.length) },
  facet: { component: FacetBlock, requires: c => Boolean(view(c)?.foreign?.length) },
  sources: { component: SourcesBlock, requires: c => Boolean(view(c)?.sources?.length) },
  findings: { component: FindingsBlock, requires: c => Boolean(view(c)?.findings?.length) },
  fields: { component: FieldsBlock, requires: c => Boolean(c.service) || details(c).some(d => d && Object.keys(d.fields).length)
    || Boolean(c.relationships?.some(entry => entry.groups.some(group => group.single))) || (c.data.entityObservations?.[c.id]?.length ?? 0) > 0 },
};
