import type { Campaign, CatalogReport, ReportData } from "../types";
import { classify, buckets, type Bucket } from "./briefing";
import { entityConnections } from "./entity-connections";
import { kindsById } from "./roles";

export function finish(c: Campaign) {
  const total = c.inScope, met = c.meeting, target = c.targetPercent ?? 100;
  if (!total || met == null || met < 0 || met > total || target < 0 || target > 100) return null;
  const required = Math.ceil(total * target / 100);
  const remaining = Object.entries(c.entities ?? {}).filter(([, e]) => !e.meeting);
  const complete = remaining.length === total - met && Object.keys(c.entities ?? {}).length === total;
  return { total, met, target, required, needed: Math.max(0, required - met), complete,
    remaining: remaining.map(([id, row]) => ({ id, reasons: row.gaps ?? [] })) };
}

export function connections(data: CatalogReport, id: string, scope?: string) {
  const kinds = kindsById(data);
  if (!Object.hasOwn(kinds, id)) throw new Error("Choose a published item");
  return entityConnections(data, id, kinds, scope);
}

// Deliberately omit observations, free text, viewer credentials and executable content.
// Rules are stored once per definition. No date ordering is inferred from snapshot labels.
type Entry = [string, string, string, Bucket];
export interface CheckSnapshot {
  format: "seikika/checks/v1";
  portal: string;
  label: string;
  definitions: [string, string, string][];
  results: Entry[];
}

export function capture(data: ReportData, label: string): CheckSnapshot {
  if (!label.trim() || !data.portal || data.sources || data.publicCatalog || data.viewer)
    throw new Error("Use a named, single-repository report without viewer-specific data.");
  const definitions: CheckSnapshot["definitions"] = [];
  const results: Entry[] = [];
  for (const [card, ruleset] of Object.entries(data.scorecards)) {
    if (ruleset.role === "meta" || data.comparisons?.[card]) continue;
    const pending = new Set(data.unassessed?.[card]);
    for (const [name, rule] of Object.entries(ruleset.rules ?? {})) {
      definitions.push([card, name, JSON.stringify([ruleset.kind, ruleset.trait, ruleset.targetKinds, ruleset.standard, ruleset.appliesTo, rule.check, rule.level, rule.basis, rule.value, rule.better, rule.unit])]);
    }
    for (const [id, score] of Object.entries(data.scores[card] ?? {})) {
      for (const [name, result] of Object.entries(score.rules ?? {})) {
        const rule = ruleset.rules?.[name];
        const state = classify(result, pending.has(id), rule, score.evidence?.[name]);
        if (state && rule) results.push([card, name, id, state]);
      }
    }
  }
  return { format: "seikika/checks/v1", portal: JSON.stringify([data.organization, data.portalName, data.portal]), label, definitions, results };
}

function index(s: CheckSnapshot) {
  if (s?.format !== "seikika/checks/v1" || typeof s.label !== "string" || !s.label.trim()
      || !Array.isArray(s.definitions) || !Array.isArray(s.results))
    throw new Error("Choose an exported Seikika check snapshot.");
  const definitions = new Map<string, string>();
  for (const row of s.definitions) {
    if (!Array.isArray(row) || row.length !== 3 || row.some(x => typeof x !== "string" || !x))
      throw new Error("Invalid rule definition");
    const key = JSON.stringify(row.slice(0, 2));
    if (definitions.has(key)) throw new Error("Repeated definition");
    definitions.set(key, row[2]);
  }
  const rows = new Map<string, { entry: Entry; rule: string }>();
  for (const row of s.results) {
    if (!Array.isArray(row) || row.length !== 4 || row.some(x => typeof x !== "string" || !x)
        || !buckets.includes(row[3])) throw new Error("Invalid check result");
    const key = JSON.stringify(row.slice(0, 3));
    const rule = definitions.get(JSON.stringify(row.slice(0, 2)));
    if (!rule || rows.has(key)) throw new Error("Unknown rule or repeated result");
    rows.set(key, { entry: row, rule });
  }
  return rows;
}

export function changes(previous: CheckSnapshot, current: CheckSnapshot) {
  if (!previous?.portal || previous.portal !== current.portal) throw new Error("These reports identify different repositories.");
  const before = index(previous), now = index(current);
  let unchanged = 0;
  const rows: { card: string; rule: string; id: string; from?: Bucket; to?: Bucket; change: string }[] = [];
  for (const key of new Set([...now.keys(), ...before.keys()])) {
    const a = before.get(key), b = now.get(key);
    const [card, rule, id] = (b ?? a)!.entry;
    const from = a?.entry[3], to = b?.entry[3];
    const change = !a ? "Added" : !b ? "Removed" : a.rule !== b.rule ? "Rule changed"
      : from === to ? "" : from === "fail" && to === "pass" ? "Recovered"
      : from === "pass" && to === "fail" ? "Regressed" : "Evidence changed";
    if (change) rows.push({ card, rule, id, from, to, change });
    else unchanged++;
  }
  return { unchanged, rows };
}

export interface SavedView { title: string; route: string }
export function savedViews(raw: string | null): SavedView[] {
  try {
    const value = JSON.parse(raw ?? "[]");
    if (Array.isArray(value)) return value.filter(v => typeof v?.title === "string" && v.title.trim()
      && typeof v.route === "string" && /^(overview|meta|catalog|entity|tracks?|campaigns?|scorecards?|rule|compare|assessments?|rubrics?)([/?]|$)/.test(v.route)
      && !v.route.includes("\\") && !Array.from(String(v.route)).some(ch => ch.charCodeAt(0) < 32) && !/(^|\/)(\.|%2e){1,2}(\/|$)/i.test(v.route.split("?")[0])).slice(0, 24);
  } catch { /* A damaged or older preference cannot prevent the report from loading. */ }
  return [];
}

// Group only disclosed edges. A missing publication is not proof of independence.
export function network(data: CatalogReport) {
  const kinds = kindsById(data);
  const groups = new Map<string, { source: string; relation: string; target: string; pairs: Map<string, [string, string]> }>();
  for (const [from, item] of Object.entries(data.entities ?? {})) {
    const source = kinds[from];
    if (!source) continue;
    for (const { to, relation } of item.relations?.out ?? []) {
      const target = kinds[to];
      if (!target || data.kinds?.[source]?.display?.relations?.[relation] === false) continue;
      const key = JSON.stringify([source, relation, target]);
      if (!groups.has(key)) groups.set(key, { source, relation, target, pairs: new Map() });
      groups.get(key)!.pairs.set(JSON.stringify([from, to]), [from, to]);
    }
  }
  const priority = (kind: string) => data.kinds?.[kind]?.model ? 1 : 0;
  return [...groups.values()].sort((a,b) => priority(a.source) - priority(b.source) || b.pairs.size - a.pairs.size || a.relation.localeCompare(b.relation));
}
