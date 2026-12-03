/**
 * The built-in blocks. Each names the component that draws it and a `requires` test: a block whose
 * data the entity lacks is left out, and so is a section left empty (entity-pages.md principle 6).
 */
import type { Component } from "vue";
import { hasEntityContext } from "../lib/entity-context";
import { kindDisplay } from "../lib/kind-display";
import type { BlockContext } from "./types";
import AboutBlock from "./blocks/AboutBlock.vue";
import ActionsBlock from "./blocks/ActionsBlock.vue";
import ContextBlock from "./blocks/ContextBlock.vue";
import FactsBlock from "./blocks/FactsBlock.vue";
import FieldsBlock from "./blocks/FieldsBlock.vue";
import LocationBlock from "./blocks/LocationBlock.vue";
import NextStepsBlock from "./blocks/NextStepsBlock.vue";
import RelationsBlock from "./blocks/RelationsBlock.vue";
import StandingsBlock from "./blocks/StandingsBlock.vue";

export interface BlockDef {
  component: Component;
  requires: (c: BlockContext) => boolean;
}

const details = (c: BlockContext) => [c.data.entities?.[c.id], ...(c.data.entityObservations?.[c.id] ?? []).map(o => o.detail)];
const scored = (c: BlockContext) => Object.keys(c.data.scores).some(name => c.data.scores[name]?.[c.id]);
const steps = (c: BlockContext) => Object.values(c.data.views?.[c.id]?.next ?? {}).some(n => n.state === "blocked" || n.state === "unrun");

export const builtinBlocks: Record<string, BlockDef> = {
  about: { component: AboutBlock, requires: c => Boolean(c.data.kinds?.[c.kind]?.description) },
  facts: { component: FactsBlock, requires: c => kindDisplay(c.data, c.kind).facts.length > 0 },
  standings: { component: StandingsBlock, requires: c => !c.data.publicCatalog && scored(c) },
  "next-steps": { component: NextStepsBlock, requires: c => !c.data.publicCatalog && steps(c) },
  relations: { component: RelationsBlock, requires: c => details(c).some(d => Boolean(d?.relations?.in.length || d?.relations?.out.length)) },
  context: { component: ContextBlock, requires: c => hasEntityContext(c.data, c.id) },
  location: { component: LocationBlock, requires: c => Boolean(c.data.views) },
  actions: { component: ActionsBlock, requires: c => Boolean(c.data.actions?.some(a => a.entities.includes(c.id))) },
  fields: { component: FieldsBlock, requires: c => Boolean(c.service) || details(c).some(d => d && Object.keys(d.fields).length) || (c.data.entityObservations?.[c.id]?.length ?? 0) > 0 },
};
