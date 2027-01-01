import { enc } from "./href";
import { modelPart, type ModelKinds, type ModelPart } from "@seikika/ui/standard-role";
import type { CatalogReport, MetaDetail, ReportData } from "../types";
import { title } from "./rings";
import type { AssessmentFilters } from "./assessments";

export interface Query extends AssessmentFilters {
  /** A perspective on the same standard. The default is its results. */
  panel?: string;
  left?: string;
  right?: string;
  edition?: string;
  evidence?: string;
  edge?: string;
  card?: string;
  page?: string;
  collection?: string;
  focus?: string;
  level?: string;
  outcome?: string;
  rule?: string;
  entity?: string;
  run?: string;
  run_target?: string;
  group?: string;
  source?: string;
  scope?: string;
  filter?: string;
  /** `meta` lists the meta-standards' items on a list page; anything else lists the standards'. */
  role?: string;
  /** `cards` or `grid`: how a list page draws its items. */
  view?: string;
}

export interface Route {
  mode: string;
  kind?: string;
  id?: string;
  name?: string;
  scorecard?: string;
  rule?: string;
  bare?: boolean;
  query?: Query;
  catalogId?: string;
}

// A wire alias for the existing check map. Old readers ignore this selector.
export const pinnedFindingView = "finding";

export function parseHash(hash: string, extraViews: readonly string[] = []): Route {
  let h = hash.replace(/^#/, "");
  const query: Query = {};
  const qi = h.indexOf("?");
  if (qi >= 0) {
    const params = new URLSearchParams(h.slice(qi + 1));
    ["q", "level", "outcome", "rule", "entity", "run", "run_target", "group", "source", "scope", "rubric", "verdict", "filter", "role", "view", "collection", "focus", "card", "page", "evidence", "edge", "edition", "panel", "left", "right"].forEach(function (k) {
      if (params.has(k)) query[k as keyof Query] = params.get(k) || "";
    });
    h = h.slice(0, qi);
    if (h === "overview" && query.view === pinnedFindingView) {
      query.view = "outcomes";
      query.edition ??= ""; // A lost pin must never silently become an unbound link.
    }
  }
  try {
    return { ...(extraViews.includes(h) ? { mode: h } : knownPath(h)), query };
  } catch {
    return { mode: "missing" };
  }
}

/** The route of a path. The report has plain objects by name, where `constructor` finds a function. */
function knownPath(h: string): Route {
  const route = parsePath(h);
  const names = [route.kind, route.id, route.name, route.scorecard, route.rule];
  return names.some(name => name !== undefined && name in Object.prototype) ? { mode: "missing" } : route;
}

export function parsePath(h: string): Route {
  if (!h || h === "overview") return { mode: "overview" };
  if (h === "meta") return { mode: "meta" };
  if (h === "actions") return { mode: "actions" };
  if (h.startsWith("action/")) return { mode: "action", id: decodeURIComponent(h.slice(7)) };
  if (h === "assessments" || h === "rubrics") return { mode: h };
  if (h.startsWith("assessment/")) return { mode: "assessment", id: decodeURIComponent(h.slice(11)) };
  if (h.startsWith("rubric/")) return { mode: "rubric", id: decodeURIComponent(h.slice(7)) };
  if (h === "catalog") return { mode: "catalog" };
  if (h.indexOf("catalog/") === 0) return { mode: "catalog", kind: decodeURIComponent(h.slice(8)) };
  if (h.indexOf("entity/") === 0) return { mode: "entity", id: decodeURIComponent(h.slice(7)) };
  if (h === "tracks") return { mode: "tracks" };
  if (h.indexOf("track/") === 0) return { mode: "tracks", name: decodeURIComponent(h.slice(6)) };
  if (h.indexOf("rule/") === 0) {
    const rest = h.slice(5);
    const cut = rest.indexOf("/");
    return { mode: "rule", scorecard: decodeURIComponent(rest.slice(0, cut)), rule: decodeURIComponent(rest.slice(cut + 1)) };
  }
  if (h === "campaigns") return { mode: "campaigns" };
  if (h.indexOf("campaign/") === 0) return { mode: "campaign", name: decodeURIComponent(h.slice(9)) };
  if (h === "compare") return { mode: "compare" };
  if (h.indexOf("compare/") === 0) return { mode: "compare", name: decodeURIComponent(h.slice(8)) };
  if (h.indexOf("scorecard/") === 0) return { mode: "scorecard", name: decodeURIComponent(h.slice(10)) };
  if (h === "scorecards") return { mode: "scorecards" };
  return { mode: "scorecard", name: decodeURIComponent(h), bare: true };
}

export function slugOf(text) {
  return String(text)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

// Track links read as their titles; the manifest name still resolves, so older links keep working.
export function trackPath(D: ReportData, name) {
  const def = (D.tracks || {})[name] || {};
  const slug = def.title ? slugOf(def.title) : "";
  const clash = Object.keys(D.tracks || {}).some(function (n) {
    return n !== name && (n === slug || slugOf(((D.tracks || {})[n] || {}).title || "") === slug);
  });
  return "track/" + enc(slug && !clash ? slug : name);
}

export function trackByPath(D: ReportData, key) {
  if ((D.tracks || {})[key]) return key;
  const hit = Object.keys(D.tracks || {}).filter(function (n) {
    return trackPath(D, n) === "track/" + enc(key);
  })[0];
  return hit || key;
}

type DetailRoute = Route & (
  | { mode: "scorecard" | "compare" | "campaign" | "tracks"; name: string }
  | { mode: "rule"; scorecard: string; rule: string }
  | { mode: "rubric" | "assessment" | "action"; id: string }
);

export function metaRoute(data: ReportData, id: string, detail: MetaDetail): DetailRoute {
  switch (detail.kind) {
    case "Scorecard": return { mode: data.comparisons?.[detail.name] ? "compare" : "scorecard", name: detail.name };
    case "Rule": return { mode: "rule", scorecard: detail.name, rule: detail.rule };
    case "Track": return { mode: "tracks", name: detail.name };
    case "Campaign": return { mode: "campaign", name: detail.name };
    case "Rubric": return { mode: "rubric", id: detail.name };
    case "Assessment": return { mode: "assessment", id };
    case "Action": return { mode: "action", id };
  }
}

// Each report's catalog, by entity id, built once: links to model entities ask for every row.
const kindsByReport = new WeakMap<ReportData, Map<string, string>>();

/** The kind `id` is listed under in the report's catalog. */
function catalogKindOf(data: ReportData, id: string): string | undefined {
  let kinds = kindsByReport.get(data);
  if (!kinds) {
    kinds = new Map(Object.entries(data.catalog).flatMap(([kind, ids]) => ids.map(i => [i, kind] as const)));
    kindsByReport.set(data, kinds);
  }
  return kinds.get(id);
}

/**
 * Whether `id` is a reserved kind's entity drawn by the page engine on the core's `model` template
 * (reserved-kinds.md §5). Its page is then its one address; older reports keep the dedicated views,
 * and so does a child portal's entity in a parent's report (`campaign:alpha/…`), whose dedicated
 * view names the child it came from.
 */
export function onModelPage(data: ReportData, id: string): boolean {
  const kind = catalogKindOf(data, id);
  const portal = /^[^:]+:([^/]+)\//.exec(id)?.[1];
  const own = !data.portalName || !portal || portal === data.portalName;
  return Boolean(own && kind && data.kinds?.[kind]?.page?.template === "model");
}

export function catalogEntityPath(data: CatalogReport, id: string): string {
  const detail = data.metaDetails[id];
  if (!detail || detail.kind !== "Action" && onModelPage(data, id)) return "entity/" + enc(id);
  const route = metaRoute(data, id, detail);
  switch (route.mode) {
    case "rule": return "rule/" + enc(route.scorecard) + "/" + enc(route.rule);
    case "tracks": return trackPath(data, route.name);
    case "scorecard":
    case "compare":
    case "campaign": return route.mode + "/" + enc(route.name);
    default: return route.mode + "/" + enc(route.id);
  }
}

/**
 * Parts of the portal's own model whose entities have their own list page. The catalog's list of a
 * kind holding that part opens the page, so a list has one address.
 */
export const PART_LISTS: Partial<Record<ModelPart, string>> = { track: "tracks", campaign: "campaigns", rubric: "rubrics", assessment: "assessments" };

/**
 * Parts of the model with a rail item of their own, by that item's id: the lists above, and the
 * scorecards. Where the item is in the rail, the kinds list leaves the part out, so it is named once.
 */
export const RAIL_PARTS: Partial<Record<ModelPart, string>> = { track: "tracks", campaign: "campaigns", rubric: "rubrics", assessment: "assessments", scorecard: "scorecards" };

/** The list page a kind's entities have of their own, if any. */
export function kindList(kind: string, kinds?: ModelKinds): string | undefined {
  const part = modelPart(kind, kinds);
  return part ? PART_LISTS[part] : undefined;
}

/** The address of the list of one kind: its own page where it has one, else the catalog's. */
export function kindListPath(kind: string, role?: string, kinds?: ModelKinds): string {
  const list = kindList(kind, kinds);
  return list ? list + (role === "meta" ? "?role=meta" : "") : "catalog/" + enc(kind);
}

/** Give old catalog detail links the same address as links from the report sections. */
export function canonicalDetailHash(data: CatalogReport, hash: string): string {
  const requested = parseHash(hash);
  if (["catalog", "entity"].includes(requested.mode) && requested.query?.view === "map") {
    const id = requested.mode === "entity" && requested.id && data.entityRedirects?.[requested.id];
    return id ? "#entity/" + enc(id) + hash.slice(hash.indexOf("?")) : hash;
  }
  if (!data.publicCatalog && hash.startsWith("#catalog/")) {
    const query = hash.indexOf("?");
    const kind = decodeURIComponent(hash.slice(9, query < 0 ? undefined : query));
    const list = kindList(kind, data.kinds);
    if (list && data.catalog[kind]) return "#" + list + (/[?&]role=meta\b/.test(hash) ? "?role=meta" : "");
  }
  if (data.publicCatalog) return hash;
  if (!hash.startsWith("#entity/")) {
    // A dedicated view of a model entity drawn on its page: that page is the address.
    const query = hash.indexOf("?");
    const route = reportRoute(data, parseHash(hash));
    return route.mode === "entity" && route.id && data.metaDetails[route.id]
      ? "#entity/" + enc(route.id) + (query >= 0 ? hash.slice(query) : "") : hash;
  }
  const { id } = parseHash(hash);
  if (!id || !data.metaDetails[id] && !data.entityRedirects?.[id]) return hash;
  const query = hash.indexOf("?");
  return "#" + catalogEntityPath(data, data.entityRedirects?.[id] ?? id) + (query >= 0 ? hash.slice(query) : "");
}

/** Resolve catalog and section links to the same detail and keep their existing URL formats. */
export function reportRoute(data: CatalogReport, route: Route): Route {
  if (route.mode === "entity" && route.id && data.entityRedirects?.[route.id]) {
    route = { ...route, id: data.entityRedirects[route.id] };
  }
  if (data.viewerMethod === "guest" && data.organization && route.mode === "entity" && route.id) {
    const legacy = /^repository:([^/]+)$/.exec(route.id);
    const id = legacy && `repository:${data.organization.toLowerCase()}/${legacy[1]}`;
    if (id && data.catalog.Repository?.includes(id)) route = { ...route, id };
  }
  if (route.mode === "entity" && route.query?.view === "map") return route;
  if (route.mode === "tracks" && route.name) route = { ...route, name: trackByPath(data, route.name) };
  if (route.mode === "scorecard" && route.name && data.comparisons?.[route.name]) route = { ...route, mode: "compare" };
  if (route.mode === "entity" && route.id && data.metaDetails[route.id]) {
    if (data.metaDetails[route.id].kind !== "Action" && onModelPage(data, route.id)) return route;
    return { ...metaRoute(data, route.id, data.metaDetails[route.id]), query: route.query, catalogId: route.id };
  }
  if (!route.id && !route.name && !route.rule) return route;
  for (const [id, detail] of Object.entries(data.metaDetails)) {
    const target = metaRoute(data, id, detail);
    if (target.mode === route.mode && target.id === route.id && target.name === route.name
        && target.scorecard === route.scorecard && target.rule === route.rule) {
      return route.mode !== "compare" && detail.kind !== "Action" && onModelPage(data, id)
        ? { mode: "entity", id, query: route.query } : { ...route, catalogId: id };
    }
  }
  return route;
}

export function missingTarget(D: ReportData, route: Route) {
  if (route.mode === "overview") {
    const view = route.query?.view;
    if (view === "study" && !D.readerEvidence) return "This report has no reader study. Open a snapshot that includes study results.";
    if (view === "history" && (D.viewer || D.sources || D.publicCatalog)) return "Check history is available in a saved report from one portal.";
    if (view === "network" && (D.sources || D.publicCatalog)) return "Open a report from one portal to explore its relationships.";
    if ((view === "sources" || view === "practices" || route.query?.source || (!view && route.query?.card)) && (!("publishedCards" in D) || !D.publishedCards || D.publicCatalog)) {
      return "This report has no published checks to compare. Open a federation report to see its sources.";
    }
  }
  if (route.bare && !(D.scorecards || {})[route.name || ""]) return "The link “#" + route.name + "” doesn't match anything in snapshot " + D.snapshot + ".";
  if (route.mode === "scorecard" && route.name && !(D.scorecards || {})[route.name]) return "No scorecard is named “" + route.name + "”.";
  if (route.mode === "tracks" && route.name && !(D.tracks || {})[route.name]) return "No track is named “" + route.name + "”.";
  if (route.mode === "rule") {
    const card = route.scorecard || "";
    const rsc = (D.scorecards || {})[card];
    if (!rsc) return "No scorecard is named “" + card + "”.";
    if (!(rsc.rules || {})[route.rule || ""]) return title(D, card) + " has no rule named “" + route.rule + "”.";
  }
  if (route.mode === "campaign" && !(D.campaigns || {})[route.name || ""]) return "No campaign is named “" + route.name + "”.";
  if (route.mode === "compare" && route.name && !(D.comparisons || {})[route.name]) return "No comparison is named “" + route.name + "”.";
  if (route.mode === "catalog" && route.kind && route.query?.view !== "map" && !(D.catalog || {})[route.kind] && !D.kinds?.[route.kind]) return "No kind is named “" + route.kind + "”.";
  if (route.mode === "entity") {
    const known = Object.values(D.catalog || {}).some(function (ids) {
      return ids.indexOf(route.id || "") >= 0;
    });
    if (!known) return "Nothing here has the id “" + route.id + "”.";
  }
  return null;
}
