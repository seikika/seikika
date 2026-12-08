import type { CatalogReport, ReportData } from "../types";
import { entitySourceKeys } from "./federation";
import { inferFieldType, type FieldType } from "./cascade-filter";

export function lineage(data: CatalogReport, source: string) {
  const path: string[] = [];
  const seen = new Set<string>();
  for (let key: string | undefined = source; key && data.sources?.[key] && !seen.has(key); key = data.sources[key].parent) {
    path.push(key);
    seen.add(key);
  }
  return path.reverse();
}

/** An entity's display name: its title, display name or name, else its id. */
export const entityLabel = (data: ReportData, id: string) => {
  const fields = data.entityOverview?.[id];
  return String(fields?.title || fields?.displayName || fields?.name || data.entitySources?.[id]?.original || id);
};

/** Filter list surfaces by source while preserving canonical identities and their observed scores. */
export function scopeReport(data: CatalogReport, scope: string): CatalogReport {
  if (!scope || !data.sources?.[scope]) return data;
  const sources = new Set(Object.keys(data.sources).filter(key => key === scope || scope !== "local" && lineage(data, key).includes(scope)));
  const included = (id: string) => entitySourceKeys(data, id).some(key => sources.has(key));
  const catalog = Object.fromEntries(Object.entries(data.catalog).map(([kind, ids]) => [kind, ids.filter(included)]));
  const items = <T>(values?: Record<string, T>) => Object.fromEntries(Object.entries(values ?? {}).filter(([id]) =>
    sources.has(data.itemSources?.[id] ?? data.entitySources?.[id]?.source ?? "local")));
  const visible = new Set(Object.values(catalog).flat());
  const entitySources = { ...data.entitySources };
  const entityOverview = { ...data.entityOverview };
  const entities = { ...data.entities };
  for (const id of visible) {
    if (sources.has(entitySources[id]?.source)) continue;
    const observations = data.entityObservations?.[id] ?? [];
    const observed = observations.find(row => row.source === scope) ?? observations.find(row => sources.has(row.source));
    if (!observed) continue;
    entitySources[id] = { source: observed.source, original: observed.original };
    entityOverview[id] = observed.overview ?? {};
    if (observed.detail) entities[id] = observed.detail;
    else delete entities[id];
  }
  const scorecards = items(data.scorecards);
  const scores: CatalogReport["scores"] = {};
  const tracks = items(data.tracks);
  for (const [name, card] of Object.entries(data.scorecards)) {
    const rows = Object.fromEntries(Object.entries(data.scores[name] ?? {}).filter(([id]) => visible.has(id)));
    if (!Object.hasOwn(scorecards, name) && (!Object.keys(rows).length || data.comparisons?.[name])) continue;
    scorecards[name] = card;
    scores[name] = rows;
    if (card.track && data.tracks?.[card.track]) tracks[card.track] = data.tracks[card.track];
  }
  return { ...data, catalog, entitySources, entityOverview, entities, scorecards, tracks, campaigns: items(data.campaigns),
    scores, comparisons: items(data.comparisons), rubrics: items(data.rubrics),
    metaDetails: Object.fromEntries(Object.entries(data.metaDetails).filter(([id]) => included(id))),
    assessmentIds: data.assessmentIds?.filter(included), actions: data.actions?.filter(action => sources.has(action.source ?? "local")),
    repoRollup: data.repoRollup?.filter(id => Object.hasOwn(scorecards, id)),
  };
}

export interface ExplorerEntry {
  id: string; kind: string; label: string; source: string; fields: Record<string, unknown>; relations: Record<string, string[]>;
}

export function explorerEntries(data: CatalogReport) {
  return Object.entries(data.catalog).flatMap(([kind, ids]) => ids.map(id => {
    const relations: Record<string, string[]> = Object.create(null);
    for (const edge of data.entities?.[id]?.relations?.out ?? []) {
      (relations[edge.relation] ??= []).push(edge.to);
    }
    return { id, kind, label: entityLabel(data, id), source: data.entitySources?.[id]?.source ?? "local",
      fields: { ...data.entities?.[id]?.fields, ...data.entityOverview?.[id] }, relations };
  }));
}

export function dimensions(entries: ExplorerEntry[]) {
  const names = new Map([["source", "Source"], ["kind", "Kind"], ["owner", "Owner"]]);
  for (const { fields, relations } of entries) {
    for (const [name, value] of Object.entries(fields)) {
      if (["boolean", "number", "string"].includes(typeof value) && name !== "owner") names.set("field:" + name, name);
    }
    for (const name of Object.keys(relations)) names.set("relation:" + name, "Relationship · " + name);
  }
  return [...names].sort((a, b) => a[1].localeCompare(b[1]));
}

export function groupValue(data: CatalogReport, entry: ExplorerEntry, dimension: string) {
  if (dimension === "kind") return entry.kind;
  if (dimension === "source") return data.sources?.[entry.source]?.title ?? data.portal;
  if (dimension.startsWith("relation:")) {
    // Keep a multi-owner set together. Each entity contributes once per group.
    const targets = entry.relations[dimension.slice(9)] ?? [];
    return targets.length ? [...new Set(targets)].sort().map(id => entityLabel(data, id)).join(", ") : "Unassigned";
  }
  const value = dimension === "owner" ? (entry.fields.ownership as { owner?: string } | null)?.owner ?? entry.fields.owner
    : entry.fields[dimension.slice(6)];
  return value == null || value === "" || typeof value === "object" ? "Unassigned" : String(value);
}

/** Grouping and property filters use the same stable key independently of the display name. */
export function groupKey(data: CatalogReport, entry: ExplorerEntry, dimension: string) {
  if (dimension === "source") return entry.source;
  if (dimension.startsWith("relation:")) return JSON.stringify([...new Set(entry.relations[dimension.slice(9)] ?? [])].sort());
  return groupValue(data, entry, dimension);
}

export function filterChoices(data: CatalogReport, entries: ExplorerEntry[], dimension: string) {
  const names = new Map<string, string>();
  for (const entry of entries) names.set(groupKey(data, entry, dimension), groupValue(data, entry, dimension));
  const counts = new Map<string, number>();
  for (const name of names.values()) counts.set(name, (counts.get(name) ?? 0) + 1);
  function context(key: string) {
    if (dimension === "source") {
      if (key.startsWith("child:")) return (JSON.parse(key.slice(6)) as string[]).join(" › ");
      return key;
    }
    if (dimension.startsWith("relation:")) return (JSON.parse(key) as string[]).join(", ");
    return key;
  }
  return Array.from(names, ([key, name]) => ({ key, label: counts.get(name)! > 1 ? name + " · " + context(key) : name }))
    .sort((a, b) => a.label.localeCompare(b.label));
}

const day = 86400000;
/** Count dated assessment records in seven UTC days ending on the newest visible observation. */
export function reviewHistory(data: CatalogReport) {
  const dated = (data.assessmentIds ?? data.catalog.Assessment ?? []).flatMap(id => {
    const at = data.entities?.[id]?.fields.at;
    if (typeof at !== "string" || !/^\d{4}-\d{2}-\d{2}/.test(at)) return [];
    const stamp = Date.parse(at.length === 10 || /(?:Z|[+-]\d\d:?\d\d)$/i.test(at) ? at : at + "Z");
    return Number.isFinite(stamp) ? [{ id, date: Math.floor(stamp / day) }] : [];
  });
  const end = dated.reduce((max, item) => Math.max(max, item.date), -Infinity);
  return { end: Number.isFinite(end) ? new Date(end * day).toISOString().slice(0, 10) : "",
    bins: new Map(dated.filter(item => end - item.date < 7).map(item => [item.id, 6 - (end - item.date)])) };
}

/**
 * The underlying value a comparison filter reads: the field itself, not its display group.
 * `null` when a field or owner is absent; `undefined` for dimensions with no raw value.
 */
export function rawValue(entry: ExplorerEntry, dimension: string): unknown {
  if (dimension.startsWith("field:")) return entry.fields[dimension.slice(6)] ?? null;
  if (dimension === "owner") return (entry.fields.ownership as { owner?: string } | null)?.owner ?? entry.fields.owner ?? null;
  return undefined;
}

/** The value type of a dimension across the entries in view. Kind, source, owner and relationships are text. */
export function dimensionType(entries: readonly ExplorerEntry[], dimension: string): FieldType {
  if (!dimension.startsWith("field:")) return "text";
  return inferFieldType(entries.map(entry => rawValue(entry, dimension)));
}

/** Entity ids the current page lists, so the explorer can start from them. Undefined on pages without a list. */
export function pageMembersOf(data: CatalogReport, route: { mode: string; name?: string; kind?: string; scorecard?: string }) {
  const { mode, name, kind, scorecard } = route;
  if (mode === "catalog" && kind) return new Set(data.catalog[kind] ?? []);
  if ((mode === "scorecard" || mode === "rule") && (name || scorecard)) return new Set(Object.keys(data.scores[name || scorecard!] ?? {}));
  if (mode === "campaign" && name) return new Set(Object.keys(data.campaigns?.[name]?.entities ?? {}));
  if (mode === "tracks" && name) return new Set(Object.entries(data.scorecards).filter(([, card]) => card.track === name)
    .flatMap(([id]) => Object.keys(data.scores[id] ?? {})));
  if (mode === "compare" && name && data.comparisons?.[name]) {
    const comparison = data.comparisons[name];
    return new Set([comparison.subject, ...comparison.peers]);
  }
  return undefined;
}
