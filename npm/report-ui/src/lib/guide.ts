import { kindRole } from "@seikika/ui/standard-role";
import type { CatalogReport } from "../types";
import { entityLabel } from "./explore";
import { reference } from "./federation-directory";
import { hrefTo } from "./nav";
import { catalogEntityPath, type Query } from "./routes";

export function scopedHref(path: string, scope?: string) {
  if (scope === undefined) return hrefTo(path);
  return hrefTo(path + (path.includes("?") ? "&" : "?") + new URLSearchParams({scope}));
}

export function guideRoute(view: string, query: Query, changes: Query = {}) {
  const params = new URLSearchParams({view});
  for (const [key,value] of Object.entries({scope:query.scope,...changes})) {
    if (value !== undefined) params.set(key,value);
  }
  return "overview?" + params;
}

export function guideHref(...args: Parameters<typeof guideRoute>) {
  return hrefTo(guideRoute(...args));
}

/** Only published relative paths are useful for navigation. Never turn them into URLs. */
function location(value: unknown) {
  if (typeof value !== "string" || !value || /[\\:]/u.test(value) || Array.from(value).some(c => c.charCodeAt(0)<32)) return "";
  const path = value.replace(/^\.\//,"");
  return path.split("/").some(part => !part || part === ".." || part === ".") ? "" : path;
}

function text(value: unknown) {
  if (typeof value !== "string") return "";
  // Markdown headings can carry a trailing table-of-contents directive.
  // Keep everything else as plain text for Vue interpolation.
  const heading = value.trim();
  const directive = "<!-- omit in toc -->";
  return heading.endsWith(directive) ? heading.slice(0,-directive.length).trimEnd() : heading;
}

export interface Entry {
  id: string;
  kind: string;
  label: string;
  description: string;
  path: string;
  source: string;
  terms: string;
}

/** Index just the visible work. A source location can have several observations
 * (size, analysis, tests). Equal paths in different publications stay separate. */
export function inventory(data: CatalogReport) {
  const entries: Entry[] = [];
  for (const [kind,ids] of Object.entries(data.catalog)) {
    if (kindRole(kind,data.kinds) === "meta") continue;
    for (const id of ids) {
      if (data.metaDetails?.[id]) continue;
      const fields = data.entities?.[id]?.fields ?? {};
      const summary = data.entityOverview?.[id] ?? {};
      const source = data.entitySources?.[id]?.source ?? "local";
      const path = location(fields.path ?? summary.path);
      const label = text(fields.title) || text(summary.title) || text(fields.displayName)
        || text(fields.name) || (path ? path.split("/").at(-1)! : text(entityLabel(data,id))) || id;
      const description = text(fields.description) || text(summary.description);
      entries.push({ id,kind,label,description,path,source,
        terms:[label,path,description,path ? "" : id,data.sources?.[source]?.title].join(" ").toLowerCase() });
    }
  }
  return entries;
}

export function locations(entries: Entry[]) {
  const rows = new Map<string,Entry[]>();
  for (const item of entries) {
    const key = JSON.stringify([item.source,item.path,item.path ? "" : item.id]);
    if (!rows.has(key)) rows.set(key,[]);
    rows.get(key)!.push(item);
  }
  return [...rows.values()];
}

/** Count distinct locations per kind. Show just one actual overlap with
 * the largest inventory so a reader can see why these counts are not additive. */
export function pathOverlap(rows: Entry[][]) {
  const places = rows.filter(group => group[0]?.path).map(group => new Set(group.map(row => row.kind)));
  const counts = new Map<string,number>();
  for (const kinds of places) for (const kind of kinds) counts.set(kind,(counts.get(kind) ?? 0)+1);
  const [first] = [...counts].sort((a,b) => b[1]-a[1]);
  if (!first) return;
  const common = new Map<string,number>();
  for (const kinds of places) {
    if (!kinds.has(first[0])) continue;
    for (const kind of kinds) if (kind !== first[0]) common.set(kind,(common.get(kind) ?? 0)+1);
  }
  const [second] = [...common].sort((a,b) => b[1]-a[1] || a[0].localeCompare(b[0]));
  if (second) return {first:first[0], size:first[1], second:second[0], other:counts.get(second[0])!, shared:second[1]};
}

/** A literal search over names and published facts. Results with a title
 * match precede path-only matches. Location is never a dependency claim. */
export function browse(entries: Entry[], {q,group,focus}: Query) {
  const term = q?.trim().toLowerCase() ?? "";
  const matches = entries.filter(item => (!group || item.kind === group)
    && (!focus || item.path.startsWith(focus + "/")) && item.terms.includes(term));
  const rows = locations(matches);
  const folders = new Map<string,number>();
  let paths = 0;
  for (const [item] of rows) {
    if (!item.path) continue;
    paths++;
    const parts = item.path.slice(focus ? focus.length + 1 : 0).split("/");
    if (parts.length > 1) folders.set(parts[0],(folders.get(parts[0]) ?? 0) + 1);
  }
  const weight = (item: Entry) => {
    if (!term) return item.description ? 0 : 1;
    const label = item.label.toLowerCase();
    if (label === term || label.startsWith(term + " ") || label.startsWith(term + ".")) return 0;
    if (label.startsWith(term)) return 1;
    return label.includes(term) ? 2 : 3;
  };
  rows.sort(([a],[b]) => weight(a) - weight(b) || a.label.localeCompare(b.label) || a.id.localeCompare(b.id));
  return {rows,paths,records:matches.length,folders:[...folders].sort(([a,x],[b,y]) => y-x || a.localeCompare(b))};
}

// An excerpt missing a step can imply a false sequence. Fall back to
// the regular inventory if any stop is missing or outside this scope.
export function readingPath(data: CatalogReport, entries: Entry[], scope?: string) {
  const path = data.readingPath;
  if (!path?.title || !path.attribution || !Array.isArray(path.steps) || !path.steps.length ||
      data.publicCatalog || data.viewerMethod === "guest") return;
  const byId = new Map(entries.map(entry => [entry.id,entry]));
  if (!path.steps.every(stop => stop?.note && stop.title && byId.has(stop.id))) return;
  return {...path,steps:path.steps.map(step => ({...step,
    entry:byId.get(step.id)!,source:typeof step.url === "string" ? reference(step.url) : undefined,
    href:scopedHref(catalogEntityPath(data,step.id),scope),
  }))};
}
