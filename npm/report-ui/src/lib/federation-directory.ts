import type { CatalogReport } from "../types";
import { entityLabel, lineage } from "./explore";
import { kindTitle } from "./kind-title";
import { hrefTo } from "./nav";
import { practices, type Practice, type Result, type State } from "./practices";

export const labels = { pass: "Passed", fail: "Failed", unknown: "Unknown", skipped: "Not evaluated" };
export type Fields = Record<string, unknown>;
export interface Finding { group: Practice; item: Result }
export interface Subject {
  id: string;
  kind: string;
  label: string;
  source: string;
  fields: Fields;
  findings: Finding[];
}
export const entityPath = (id: string) => "entity/" + encodeURIComponent(id);
export function link(path: string, params: Record<string, string> = {}) {
  return hrefTo(path + "?" + new URLSearchParams({ scope: "", ...params }));
}
export const publication = (source: string) => link("overview", { source });
export const compare = (group: Practice, options: Record<string, string> = {}) =>
  link("overview", { view: "practices", card: group.items[0].card, rule: group.key, ...options });
export function count(rows: { state: State }[]) {
  const counts = { pass: 0, fail: 0, unknown: 0, skipped: 0 };
  for (const row of rows) counts[row.state]++;
  return counts;
}

// Prefer a directory when readers would otherwise browse the same check
// across independent publications. Don't replace a portal's own workflows.
export function directoryFirst(data: CatalogReport) {
  if (data.assessmentIds?.length || data.readerEvidence || data.federationStatus?.pending ||
    Object.values(data.entityObservations ?? {}).some(list => list.length > 1) ||
    Object.entries(data.kinds ?? {}).some(([key,kind]) => data.catalog[key]?.length && !kind.model && (kind.page || kind.display?.template)) ||
    !data.publishedCards || data.publicCatalog || data.viewer || data.lifecycle || data.sharedStandards ||
    [data.tracks, data.campaigns, data.actions, data.comparisons, data.rubrics, data.collections].some(x => x && Object.keys(x).length) ||
    Object.values(data.scorecards).some(c => c.role === "meta" || c.standard || c.compare)) return false;
  const seen = new Map<string, Set<string>>();
  for (const [id, row] of Object.entries(data.publishedCards)) {
    const key = JSON.stringify([row.name, row.definition]);
    const publishers = seen.get(key) ?? new Set<string>();
    publishers.add(data.itemSources?.[id] ?? "local");
    if (publishers.size >= 5) return true;
    seen.set(key, publishers);
  }
  return false;
}

function append<K,V>(index: Map<K,V[]>, key: K, item: V) {
  const list = index.get(key) ?? [];
  list.push(item);
  index.set(key, list);
}

export function directory(data: CatalogReport, scope = "") {
  const groups = practices(data);
  const cards = new Map<string, Finding[]>();
  const subjects = new Map<string, Subject>();
  const bySource = new Map<string, Subject[]>();
  const kinds = new Map<string, Subject[]>();
  const sources = Object.entries(data.sources ?? {}).filter(([key, s]) =>
    !s.repository && (!scope || key === scope || scope !== "local" && lineage(data, key).includes(scope)));
  for (const [kind, ids] of Object.entries(data.catalog)) {
    for (const id of ids) {
      if (data.metaDetails[id]) continue;
      const source = data.entitySources?.[id]?.source ?? "local";
      const row: Subject = { id, source, kind, fields: data.entities?.[id]?.fields ?? {}, label: entityLabel(data,id), findings: [] };
      subjects.set(id,row);
      append(kinds,kind,row);
      append(bySource,source,row);
    }
  }
  for (const group of groups) for (const item of group.items) {
    const finding = { group, item };
    append(cards,item.card,finding);
    subjects.get(item.id)?.findings.push(finding);
  }
  const inventory = [...kinds].map(([kind, rows]) => ({
    kind, rows, title: kindTitle(data,kind), description: data.kinds?.[kind]?.description,
  }));
  return { groups, cards, subjects, bySource, inventory, sources };
}
export type Directory = ReturnType<typeof directory>;

// A facet indexes the values actually published, never editorial buckets.
// Missing values remain in the denominator even when a field is sparse.
export function facets(rows: { fields: Fields }[]) {
  const values = new Map<string, Set<string>>();
  for (const row of rows) for (const [key, value] of Object.entries(row.fields)) {
    if (typeof value !== "string" || !value || value.length > 50 || /^https?:/.test(value)) continue;
    if (!values.has(key)) values.set(key, new Set());
    const options = values.get(key)!;
    if (options.size <= 24) options.add(value);
  }
  return new Map([...values].filter(([, set]) => set.size > 1 && set.size <= 24)
    .sort(([a],[b]) => a.localeCompare(b)));
}

export function breakdown(rows: Result[], field: string) {
  const buckets = new Map<string | undefined, Result[]>();
  for (const item of rows) {
    const value = item.fields[field];
    append(buckets, typeof value === "string" && value ? value : undefined, item);
  }
  return [...buckets].map(([name, items]) => ({ name, n: items.length, counts: count(items) }))
    .sort((a,b) => b.n - a.n);
}
export const includes = (value: string, q: string) => value.toLowerCase().includes(q.trim().toLowerCase());
export const pageSize = 16;
export function paginate<T>(items: T[], requested?: string) {
  const pages = Math.max(1, Math.ceil(items.length / pageSize));
  const page = Math.min(pages, Math.max(1, Math.floor(Number(requested)) || 1));
  return { page, pages, rows: items.slice((page - 1) * pageSize, page * pageSize) };
}

// Prefer a complete, repeated dimension with a small number of groups.
// Traces, revisions and rule verdicts can still be chosen explicitly.
export function initialGroup(rows: Result[], fields = facets(rows)) {
  return [...fields].filter(([key, values]) =>
    values.size < rows.length && ![...values].some(v => ["pass","fail","unknown","skipped"].includes(v))
    && rows.every(r => values.has(String(r.fields[key]))))
    .sort((a,b) => a[1].size - b[1].size)[0]?.[0];
}

// Presentation only. Show a field as a direct input only for a simple
// comparison, never guess at dependencies in nested or compound expressions.
export function directInput(group: Practice, item: Result) {
  const field = /^entity\.([a-zA-Z_]\w*)\s*(?:==|!=|<=|>=|<|>)\s*(?:'[^']*'|"[^"]*"|true|false|-?\d+(?:\.\d+)?)$/.exec(group.rule.check)?.[1];
  if (!field || !Object.hasOwn(item.fields,field)) return;
  const value = item.fields[field];
  if (value == null || typeof value === "object") return;
  return { field, value: String(value) };
}

// Shorten only the visible text. Keep the domain and location on the link.
// A non-URL evidence string must remain literal, including malformed URLs.
export function reference(text: string) {
  if (!/^https:\/\/[^\s]+$/.test(text)) return;
  try {
    const url = new URL(text);
    if (url.username || url.password) return;
    const tail = url.pathname.split("/").filter(Boolean).at(-1) ?? "";
    const name = /^[a-f\d]{32,}$/i.test(tail) ? tail.slice(0,12) + "…" : tail;
    return { url:text, label:url.host + (name ? " / " + name : "") + url.hash };
  } catch { return; }
}
