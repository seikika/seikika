import { hrefTo } from "./nav";
import { kindRole, type ModelKinds } from "@seikika/ui/standard-role";
import type { CatalogReport } from "../types";
import { kindTitle } from "./kind-title";

/** A way to group scored entities for comparison. */
export type StandingDimension = "owner" | "source" | "kind";

export const DIMENSION_LABEL: Record<StandingDimension, string> = { owner: "Owner", source: "Source", kind: "Kind" };

const LADDER = ["none", "bronze", "silver", "gold"] as const;
type Ladder = (typeof LADDER)[number];

/** One group's standing: how many entities, and how their weakest levels spread. */
export interface Standing {
  key: string;
  label: string;
  href?: string;
  entities: number;
  levels: Record<Ladder, number>;
  atTop: number;
  /** Share of entities at the top level of every scorecard that rates them, 0–100. */
  topShare: number;
  /** Share at none, 0–100. */
  noneShare: number;
}

interface SummaryLike {
  worst: Record<string, string>;
  atTop: string[];
  kindOf: Record<string, string>;
}

function ownerOf(data: CatalogReport, id: string): string | undefined {
  const overview = data.entityOverview?.[id] as Record<string, unknown> | undefined;
  const fields = data.entities?.[id]?.fields as Record<string, unknown> | undefined;
  const ownership = (overview?.ownership ?? fields?.ownership) as { owner?: unknown } | undefined;
  const owner = ownership?.owner ?? overview?.owner ?? fields?.owner;
  return typeof owner === "string" && owner ? owner : undefined;
}

/** Entities the work standards rate. Meta-standard subjects (rules, scorecards …) belong to operators. */
export function workEntities(summary: SummaryLike, kinds?: ModelKinds): string[] {
  return Object.keys(summary.worst).filter(id => kindRole(summary.kindOf[id] ?? "", kinds) !== "meta").sort();
}

/** Dimensions with at least two groups among the work entities, most specific first. */
export function standingDimensions(data: CatalogReport, summary: SummaryLike): StandingDimension[] {
  const ids = workEntities(summary, data.kinds);
  const distinct = (fn: (id: string) => string | undefined) => new Set(ids.map(fn).filter(Boolean)).size;
  const out: StandingDimension[] = [];
  if (distinct(id => ownerOf(data, id)) >= 2) out.push("owner");
  if (data.sources && distinct(id => data.entitySources?.[id]?.source ?? "local") >= 2) out.push("source");
  if (distinct(id => summary.kindOf[id]) >= 2) out.push("kind");
  return out;
}

/** Group the work entities and rank them, weakest first: most at none, then least at the top level. */
export function standings(data: CatalogReport, summary: SummaryLike, dimension: StandingDimension): Standing[] {
  const atTop = new Set(summary.atTop);
  const groups = new Map<string, Standing>();
  for (const id of workEntities(summary, data.kinds)) {
    let key: string, label: string, href: string | undefined;
    if (dimension === "owner") {
      key = ownerOf(data, id) ?? "";
      label = key || "No owner";
    } else if (dimension === "source") {
      key = data.entitySources?.[id]?.source ?? "local";
      label = data.sources?.[key]?.title ?? data.portal;
      href = hrefTo("overview?" + new URLSearchParams({ scope: key }));
    } else {
      key = summary.kindOf[id] ?? "";
      label = kindTitle(data, key);
      href = hrefTo("catalog/" + encodeURIComponent(key));
    }
    let group = groups.get(key);
    if (!group) {
      group = { key, label, href, entities: 0, levels: { none: 0, bronze: 0, silver: 0, gold: 0 }, atTop: 0, topShare: 0, noneShare: 0 };
      groups.set(key, group);
    }
    group.entities++;
    const level = (LADDER as readonly string[]).includes(summary.worst[id]) ? summary.worst[id] as Ladder : "none";
    group.levels[level]++;
    if (atTop.has(id)) group.atTop++;
  }
  const share = (n: number, of: number) => of ? Math.round((100 * n) / of) : 0;
  return [...groups.values()].map(group => ({ ...group, topShare: share(group.atTop, group.entities), noneShare: share(group.levels.none, group.entities) }))
    .sort((a, b) => b.levels.none / b.entities - a.levels.none / a.entities || a.atTop / a.entities - b.atTop / b.entities
      || b.entities - a.entities || a.label.localeCompare(b.label));
}
