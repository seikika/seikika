/**
 * What each reserved kind's own section shows (docs/design/reserved-kinds.md §5). The model kinds
 * that have a dedicated view of their own (scorecards, rules, tracks, campaigns, rubrics and
 * assessments) show that view's body; the rest are worked out here from the report.
 */
import { kindRole } from "@seikika/ui/standard-role";
import { hrefTo } from "../../lib/nav";
import { catalogEntityPath, metaRoute, type Route } from "../../lib/routes";
import { rankLevel } from "../../lib/rules";
import { shortId } from "../../lib/rings";
import type { BlockContext } from "../types";

/** One entity in an own section; `href` is left out for one this report does not list. */
export interface OwnRow { id: string; label: string; href?: string; level?: string; note?: string }

/** A non-blank string, else undefined. */
export const str = (v: unknown) => typeof v === "string" && v.trim() ? v : undefined;
/** The strings in a list field. */
export const list = (v: unknown): string[] => Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];

export function fieldsOf(c: BlockContext, id = c.id): Record<string, unknown> {
  return c.data.entities?.[id]?.fields ?? {};
}

/** The name an entity's page heads with: its title, display name or name, else the short id. */
export function nameOf(c: BlockContext, id: string): string {
  const f = fieldsOf(c, id);
  return str(f.title) ?? str(f.displayName) ?? str(f.name) ?? shortId(id);
}

function row(c: BlockContext, id: string, note?: string): OwnRow {
  return {
    id, label: nameOf(c, id), note, href: hrefTo(catalogEntityPath(c.data, id)),
    level: c.data.publicCatalog ? undefined : c.summary.worst[id],
  };
}

/** Weakest first, then by name. */
export function weakestFirst(rows: OwnRow[]): OwnRow[] {
  return rows.sort((a, b) => rankLevel(a.level) - rankLevel(b.level) || a.label.localeCompare(b.label));
}

/** The owner an entity names: CODEOWNERS authority's verified or inferred owner, or an `owner` ref. */
export function ownerOf(c: BlockContext, id: string): string | undefined {
  const f = fieldsOf(c, id);
  const authority = f.ownership as { owner?: unknown } | undefined;
  return str(authority?.owner) ?? str(f.owner);
}

/**
 * Every entity whose owner is one of `owners`, weakest first, as Home counts them. The portal's own
 * standards and campaigns come after the work, which is what most readers look for.
 */
export function ownedBy(c: BlockContext, owners: ReadonlySet<string>): OwnRow[] {
  const ids = Object.keys(c.summary.kindOf).filter(id => {
    const owner = ownerOf(c, id);
    return owner !== undefined && owners.has(owner);
  });
  const rows = (model: boolean) =>
    weakestFirst(ids.filter(id => Boolean(c.data.metaDetails[id]) === model).map(id => row(c, id, c.summary.kindOf[id])));
  return [...rows(false), ...rows(true)];
}

/** A group: what it owns, its subgroups, and its members. */
export function groupOwn(c: BlockContext) {
  const f = fieldsOf(c);
  const groups = c.data.catalog.Group ?? [];
  const subgroups = groups.filter(id => fieldsOf(c, id).parent === c.id).map(id => row(c, id));
  const members = list(f.members).map(login => "user:" + login).map(id => c.summary.kindOf[id] ? row(c, id) : { id, label: id.slice(5) });
  const memberGroups = list(f.memberGroups).filter(id => c.summary.kindOf[id]).map(id => row(c, id));
  // Things that name no owner of their own fall to their kind's or the portal's.
  const byDefault = Object.entries(c.data.views ?? {}).filter(([id, { owner }]) => (["Group", "User"].includes(c.summary.kindOf[id]) || kindRole(c.summary.kindOf[id], c.data.kinds) !== "meta") && owner?.owner === c.id && (owner.source === "kind" || owner.source === "portal")).length;
  return { byDefault, owned: ownedBy(c, new Set([c.id])), subgroups: weakestFirst(subgroups), members, memberGroups };
}

/** A user: the groups that list them, and what those groups own. */
export function userOwn(c: BlockContext) {
  const login = c.id.replace(/^user:/, "");
  const groups = (c.data.catalog.Group ?? []).filter(id => list(fieldsOf(c, id).members).includes(login));
  return { groups: groups.map(id => row(c, id)), owned: ownedBy(c, new Set(groups)) };
}

/**
 * Whether `id`, a model entity named `<kind>:<portal>/…`, belongs to this report's portal. A
 * portal this one `describes` has its model listed here, but its catalog is in its own report.
 */
export function inThisReport(c: BlockContext, id = c.id): boolean {
  const portal = /^[^:]+:([^/]+)/.exec(id)?.[1];
  return !c.data.portalName || portal === c.data.portalName;
}

/** A kind: its entities, weakest first. Model kinds are named `<portal>/<Kind>` in the id. */
export function kindOwn(c: BlockContext) {
  const name = str(fieldsOf(c).name) ?? c.id.replace(/^kind:[^/]*\//, "");
  const ids = c.data.catalog[name] ?? [];
  return { name, rows: weakestFirst(ids.map(id => row(c, id))) };
}

/** A field: how many entities of its kind hold each value, most common first. */
export function fieldOwn(c: BlockContext) {
  const f = fieldsOf(c);
  const kind = str(f.kind) ?? "";
  const name = str(f.name) ?? c.id.replace(/^.*\./, "");
  const ids = c.data.catalog[kind] ?? [];
  const counts = new Map<string, number>();
  let missing = 0;
  for (const id of ids) {
    const value = fieldsOf(c, id)[name];
    if (value === undefined || value === null) { missing++; continue; }
    const key = typeof value === "string" ? value : JSON.stringify(value);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const values = [...counts].map(([value, n]) => ({ value, n })).sort((a, b) => b.n - a.n || a.value.localeCompare(b.value));
  return { kind, name, total: ids.length, missing, values };
}

/** The portal: its entities per kind, largest first. */
export function portalOwn(c: BlockContext) {
  return Object.entries(c.data.catalog).map(([kind, ids]) => ({ kind, n: ids.length }))
    .filter(k => k.n > 0).sort((a, b) => b.n - a.n || a.kind.localeCompare(b.kind));
}

/** The dedicated view a model entity's own section reuses, if it has one in this report. */
export function ownView(c: BlockContext): Route | undefined {
  const detail = c.data.metaDetails[c.id];
  if (!detail || detail.kind === "Action") return undefined;
  return metaRoute(c.data, c.id, detail);
}

/** Whether the own section has anything to show. */
export function hasOwn(c: BlockContext): boolean {
  switch (c.kind) {
    case "Group": case "User": case "Kind": case "Field": case "Portal": case "Action": case "Language": case "Unit": return true;
    case "PortalConnector": return Object.keys(fieldsOf(c)).length > 0;
    default: return Boolean(ownView(c));
  }
}
