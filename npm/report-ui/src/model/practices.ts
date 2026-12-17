import type { CatalogReport, RuleDef } from "../types";
import { entityLabel } from "./subjects";

/** A store may supply the selected scorecards and referenced facts alone.
 * Source and entity IDs have already been resolved for this report edition. */
export type PracticeInput = Pick<CatalogReport,
  "sources" | "scorecards" | "publishedCards" | "scores" | "itemSources" |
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
  evidence: string[];
  fields: Record<string, unknown>;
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
    const publisher = data.sources?.[source]?.title ?? source;
    const identity = JSON.stringify([name, definition, policy.standard]);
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
      for (const [id, score] of Object.entries(data.scores[card] ?? {})) {
        const result = score.rules?.[key];
        const state = score.level === "skipped" ? "skipped" : result === "pass" || result === "fail" ? result : "unknown";
        const evidence = score.evidence?.[key];
        // An alias can point at a canonical parent. Only show this source's fields.
        const observed = data.entityObservations?.[id]?.find(row => row.source === source);
        const fields = (observed ? observed.detail : data.entitySources?.[id]?.source === source ? data.entities?.[id] : null)?.fields ?? {};
        group.items.push({ id, label: entityLabel(data, id), source, publisher, card, state,
          evidence: Array.isArray(evidence) ? evidence : evidence ? [evidence] : [], fields });
        group.publishers.add(source);
        group.counts[state]++;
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
