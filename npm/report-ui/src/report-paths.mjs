// The pages a path-routed report needs: one per address the report links to (D01M8X6TNQA34YD06YRCKPH2WYX).
// Pure: it reads only the snapshot, so the integration and its tests list the same pages.
import { configureRouting, hrefTo } from "./lib/nav.ts";

const enc = encodeURIComponent;

// The section pages every report has, whether or not this snapshot fills them.
const SECTIONS = ["", "meta", "catalog", "tracks", "campaigns", "scorecards", "compare", "assessments", "rubrics", "actions"];

function slugOf(text) {
  return String(text).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

// Mirrors `trackPath` in lib/routes.ts: a track's address is its title's slug unless another track has it.
export function trackRoute(data, name) {
  const tracks = data.tracks ?? {};
  const title = tracks[name]?.title;
  const slug = title ? slugOf(title) : "";
  const clash = Object.keys(tracks).some(other => other !== name && (other === slug || slugOf(tracks[other]?.title ?? "") === slug));
  return "track/" + enc(slug && !clash ? slug : name);
}

/** Every route the snapshot's links can reach, in the form the report writes them (`entity/crate%3Acli`). */
export function reportRoutes(data) {
  const routes = new Set(SECTIONS);
  const add = route => routes.add(route);
  const catalog = data.catalog ?? {};
  for (const [kind, ids] of Object.entries(catalog)) {
    add("catalog/" + enc(kind));
    for (const id of ids ?? []) add("entity/" + enc(id));
  }
  for (const name of Object.keys(data.tracks ?? {})) add(trackRoute(data, name));
  for (const name of Object.keys(data.campaigns ?? {})) add("campaign/" + enc(name));
  for (const [name, card] of Object.entries(data.scorecards ?? {})) {
    add((data.comparisons?.[name] ? "compare/" : "scorecard/") + enc(name));
    if (data.comparisons?.[name]) add("scorecard/" + enc(name));
    for (const rule of Object.keys(card?.rules ?? {})) add("rule/" + enc(name) + "/" + enc(rule));
  }
  for (const name of Object.keys(data.comparisons ?? {})) add("compare/" + enc(name));
  for (const id of Object.keys(data.rubrics ?? {})) add("rubric/" + enc(id));
  const assessments = data.assessmentIds ?? (data.assessmentKinds ?? ["Assessment"]).flatMap(kind => catalog[kind] ?? []);
  for (const id of assessments) add("assessment/" + enc(id));
  for (const id of catalog.Action ?? []) add("action/" + enc(id));
  for (const [id, detail] of Object.entries(data.metaDetails ?? {})) {
    if (detail.kind === "Scorecard") add((data.comparisons?.[detail.name] ? "compare/" : "scorecard/") + enc(detail.name));
    else if (detail.kind === "Rule") add("rule/" + enc(detail.name) + "/" + enc(detail.rule));
    else if (detail.kind === "Track") add(trackRoute(data, detail.name));
    else if (detail.kind === "Campaign") add("campaign/" + enc(detail.name));
    else if (detail.kind === "Rubric") add("rubric/" + enc(detail.name));
    else if (detail.kind === "Assessment") add("assessment/" + enc(id));
    else if (detail.kind === "Action") add("action/" + enc(id));
  }
  return [...routes];
}

// Characters a static host cannot map from a URL to a file, after it decodes the URL.
const UNSAFE = /[?#%\\\s\u0000-\u001f\u007f]/;

/**
 * The page path, relative to the report's base, that serves a route in path mode, such as
 * `entity/crate:seikika-cli`; `""` for the overview; `null` when no static file can serve it,
 * such as an id with an encoded slash or a space. Those routes still open from a link inside the report.
 */
export function pagePath(route) {
  configureRouting({ mode: "path", base: "" });
  try {
    const href = hrefTo(route);
    if (/%2F/i.test(href)) return null;
    const path = decodeURIComponent(href).replace(/^\/|\/$/g, "");
    return UNSAFE.test(path) || path.split("/").some(part => part === "." || part === "..") ? null : path;
  } finally {
    configureRouting({ mode: "hash" });
  }
}

const SECTION_TITLES = {
  meta: "Meta-standards", catalog: "Catalog", tracks: "Tracks", campaigns: "Campaigns", scorecards: "Scorecards",
  compare: "Compare", assessments: "Assessments", rubrics: "Rubrics", actions: "Actions",
};

/**
 * A page title before the report renders, such as `Crate · Seikika for Seikika`. The report replaces
 * it with the page's heading once it loads; this one is for readers and crawlers without scripts.
 */
export function routeTitle(data, route) {
  const portal = data.portal || "Seikika report";
  const [head, ...rest] = route.split("/");
  const name = decodeURIComponent(rest.join("/"));
  const card = data.scorecards?.[name];
  let label = rest.length ? null : SECTION_TITLES[head] ?? null;
  if (head === "catalog") label = rest.length ? data.kinds?.[name]?.title || name : "Catalog";
  else if (head === "entity") label = String(data.entityOverview?.[name]?.title ?? name);
  else if (head === "scorecard" || head === "compare" && rest.length) label = card?.title || name;
  else if (head === "rule") {
    const cardName = decodeURIComponent(rest[0]);
    const rule = decodeURIComponent(rest.slice(1).join("/"));
    label = (data.scorecards?.[cardName]?.rules?.[rule]?.title || rule) + " · " + (data.scorecards?.[cardName]?.title || cardName);
  } else if (head === "track") {
    const track = Object.entries(data.tracks ?? {}).find(([key]) => trackRoute(data, key) === route);
    label = track ? track[1]?.title || track[0] : name;
  } else if (head === "campaign") label = data.campaigns?.[name]?.title || name;
  else if (head === "rubric") label = data.rubrics?.[name]?.name || name;
  else if (head === "assessment" || head === "action") label = name;
  return label ? label + " · " + portal : portal;
}

/** The pages of a path-routed report, each with its route, page path and title, skipping routes no file can serve. */
export function reportPaths(data) {
  const pages = new Map();
  for (const route of reportRoutes(data)) {
    const path = pagePath(route);
    if (path !== null && !pages.has(path)) pages.set(path, route);
  }
  return [...pages].map(([path, route]) => ({ path, route, title: routeTitle(data, route) }));
}
