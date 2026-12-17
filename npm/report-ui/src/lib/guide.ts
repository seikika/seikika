import type { Entry } from "../model/inventory";
export type { Entry };
export { browse, inventory, pathOverlap, locations } from "../model/inventory";
import type { CatalogReport } from "../types";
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
