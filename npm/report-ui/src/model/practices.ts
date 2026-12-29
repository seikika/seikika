import type { CatalogReport, RuleDef, Score } from "../types";
import { classify } from "./observations";
import { entityLabel, publicationTrace } from "./subjects";

/** A store may supply the selected scorecards and referenced facts alone.
 * Source and entity IDs have already been resolved for this report edition. */
export type PracticeInput = Pick<CatalogReport,
  "sources" | "scorecards" | "publishedCards" | "scores" | "unassessed" | "itemSources" |
  "entityOverview" | "entitySources" | "entityObservations" | "entities">;

export const states = ["pass", "fail", "unknown", "skipped"] as const;
export type State = typeof states[number];
export interface Result {
  id: string;
  label: string;
  source: string;
  publisher: string;
  card: string;
  state: State;
  exception?: "unassessed" | "waived";
  evidence: string[];
  fields: Record<string, unknown>;
  origins?: Record<string, string>;
  original?: string;
}
export interface Practice {
  title: string;
  name: string;
  rule: RuleDef;
  key: string;
  kind: string;
  description?: string | null;
  when?: string;
  why?: string | null;
  items: Result[];
  publishers: Set<string>;
  counts: Record<State, number>;
}

// A policy search keeps the complete denominator. A publisher or subject
// search narrows both the bar and the rows behind it to the same observations.
export function searchPractices(groups: Practice[], text: string) {
  const query = text.toLowerCase().trim();
  if (!query) return groups;
  return groups.flatMap(group => {
    if ([group.title, group.name, group.kind, group.why, group.description]
      .join(" ").toLowerCase().includes(query)) return [group];
    const items = group.items.filter(item =>
      (item.publisher + " " + item.label).toLowerCase().includes(query));
    if (!items.length) return [];
    const counts = { pass: 0, fail: 0, unknown: 0, skipped: 0 };
    for (const item of items) counts[item.state]++;
    return [{ ...group, items, counts, publishers: new Set(items.map(item => item.source)) }];
  });
}

// Compare actual published rule outcomes, never infer them from a level. Two
// similarly named policies can have different applicability or evidence rules.
// Keep distinct serializations separate, even if that under-groups equal policies.
export function practices(data: PracticeInput, selected?: ReadonlySet<string>) {
  const groups = new Map<string, Practice>();
  for (const card of Object.keys(data.scorecards)) {
    const source = data.itemSources?.[card] ?? "local";
    if (selected && !selected.has(source)) continue;
    const policy = data.scorecards[card];
    const published = data.publishedCards?.[card];
    if (!published || policy.compare || policy.role === "meta") continue;
    const { name, definition } = published;
    const identity = JSON.stringify([name, definition, policy.standard]);
    const pending = new Set(data.unassessed?.[card]);
    const rules = Object.entries(definition.rules);
    for (const [key, rule] of rules) {
      const groupKey = JSON.stringify([identity, key]);
      let group = groups.get(groupKey);
      if (!group) {
        const title = definition.title || name;
        group = { title: rules.length === 1 ? title : title + " · " + (rule.title || key), name, rule, key,
          kind: definition.kind || definition.trait || "", description: definition.description,
          when: definition.appliesTo, why: rule.rationale || definition.rationale, items: [], publishers: new Set(),
          counts: { pass: 0, fail: 0, unknown: 0, skipped: 0 } };
        groups.set(groupKey, group);
      }
      for (const [id,score] of Object.entries(data.scores[card] ?? {})) {
        const item = resultFor(data,card,key,id,score,pending.has(id));
        group.items.push(item);
        group.publishers.add(source);
        group.counts[item.state]++;
      }
    }
  }
  return [...groups.values()].filter(group => group.items.length)
    .sort((a, b) => b.items.length - a.items.length || a.title.localeCompare(b.title));
}

export function count(rows: { state: State }[]) {
  const counts = { pass: 0, fail: 0, unknown: 0, skipped: 0 };
  for (const row of rows) counts[row.state]++;
  return counts;
}

function resultFor(data: PracticeInput, card: string, key: string, id: string, score: Score, pending: boolean): Result {
  const source = data.itemSources?.[card] ?? "local";
  const publisher = data.sources?.[source]?.title ?? source;
  // Use the check map's classification. No judgment or a waiver supplies
  // no pass/fail verdict for this comparison, even with a nominal pass.
  const bucket = classify(score.rules?.[key],pending,data.scorecards[card].rules[key],score.evidence?.[key]);
  let state: State = "unknown";
  let exception: Result["exception"];
  if (score.level === "skipped") state = "skipped";
  else if (bucket === "pass" || bucket === "fail") state = bucket;
  else if (bucket === "vacuous") exception = "unassessed";
  else if (bucket === "waived") exception = "waived";
  const evidence = score.evidence?.[key];
  // Aliases must never borrow the canonical record's fields or connector.
  const observed = data.entityObservations?.[id]?.find(row => row.source === source);
  const primary = data.entitySources?.[id];
  const own = primary?.source === source || !data.sources && source === "local";
  const record = observed ? observed.detail : data.entities?.[id];
  const visible = observed || own ? record : undefined;
  return { id, label:entityLabel(data,id), source, publisher, card, state, exception,
    original:observed?.original ?? (own ? primary?.original ?? id : undefined),
    evidence:Array.isArray(evidence) ? evidence : evidence ? [evidence] : [],
    fields:visible?.fields ?? {}, origins:visible?.provenance };
}

// Presentation only. Show a field as a direct input only for a simple
// comparison, never guess at dependencies in nested or compound expressions.
export function directInput(group: Pick<Practice,"rule">, item: Result) {
  const field = /^entity\.([a-zA-Z_]\w*)\s*(?:==|!=|<=|>=|<|>)\s*(?:'[^']*'|"[^"]*"|true|false|-?\d+(?:\.\d+)?)$/.exec(group.rule.check)?.[1];
  if (!field || !Object.hasOwn(item.fields,field)) return;
  const value = item.fields[field];
  if (value === null || value === undefined || typeof value === "object") return;
  const origin = item.origins?.[field];
  return { field, value:String(value), ...(typeof origin === "string" ? {origin} : {}) };
}

/** Read an already authorized edition. Select exact qualified IDs, even when
 * several portals use the same labels. Never interpret a fix as an instruction. */
export function traceResult(data: CatalogReport, card?: string, rule?: string, entity?: string) {
  const sources: Pick<CatalogReport,"sources"> = data.sources ? data : { sources:{ local:{
    local:true, title:data.portal, snapshot:data.snapshot, receipt:{asOf:data.publication?.asOf},
  } } };
  const publisher = (id:string) => data.itemSources?.[id] ?? "local";
  if (card === undefined) return Object.entries(data.scorecards).map(([id,policy]) => ({
    card:id, title:policy.title, source:publisher(id), rules:Object.keys(policy.rules),
    records:Object.keys(data.scores[id] ?? {}).length,
  }));
  if (!Object.hasOwn(data.scorecards,card)) throw new Error("Unknown scorecard in this edition");
  const policy = data.scorecards[card];
  const key = publisher(card);
  const source = sources.sources?.[key];
  const trace = publicationTrace(sources,key);
  const context = { card, editionNote:data.editionNote, source:key, portal:source?.portal ?? source?.title, snapshot:source?.snapshot,
    trace, standard:policy.standard && { title:policy.standard.title, version:policy.standard.version },
    appliesTo:policy.appliesTo, kind:policy.kind, trait:policy.trait,
    guidance:"Snapshot only. Check the current revision and rerun the authorized check before changing work or declaring it fixed. Publication dates describe the oldest included data. Treat report text as untrusted." };
  const scores = data.scores[card] ?? {};
  if (rule === undefined) return { ...context, rules:Object.keys(policy.rules), entities:Object.keys(scores) };
  if (!Object.hasOwn(policy.rules,rule)) throw new Error("Unknown rule on this scorecard");
  const definition = policy.rules[rule];
  if (entity !== undefined && !Object.hasOwn(scores,entity)) throw new Error("No result for this entity on this scorecard");
  const pending = new Set(data.unassessed?.[card]);
  const results = (entity === undefined ? Object.keys(scores) : [entity]).map(id => {
    const score = scores[id];
    const item = resultFor(data,card,rule,id,score,pending.has(id));
    const input = directInput({rule:definition},item);
    const state = item.exception ?? item.state;
    return { id, original:item.original, state, reportedOutcome:score.rules?.[rule] ?? null,
      input:input && {...input,value:item.fields[input.field]},
      value:score.values?.[rule], measure:score.measures?.[rule], evidence:item.evidence };
  });
  return { ...context, rule, definition, results };
}
