import { collectionRole, kindRole, scorecardRole, type StandardRole } from "@seikika/ui/standard-role";
import type { CatalogReport, ReportData } from "../types";
import { assessmentIndex } from "./assessments";
import { kindList } from "./routes";
import { targetKinds } from "./scorecard-target";
import { summarize, type Summary } from "./summary";
import type { Route } from "./routes";

/** Whether a report has both standards and meta-standards, so the two get separate pages. */
export function hasBothRoles(data: Pick<ReportData, "scorecards">): boolean {
  const roles = new Set(Object.values(data.scorecards).map(card => scorecardRole(card)));
  return roles.has("meta") && roles.has("standard");
}

/** Count scorecards per role. Comparisons count as neither; a card with no role counts as a standard, as `roleScoped` lists it. */
export function roleCounts(data: CatalogReport): Record<StandardRole, number> {
  const counts = { standard: 0, meta: 0 };
  for (const [name, card] of Object.entries(data.scorecards)) {
    if (data.comparisons?.[name]) continue;
    counts[scorecardRole(card) ?? "standard"]++;
  }
  return counts;
}

/**
 * The report as one role's index sees it: only that role's scorecards and their scores.
 * Comparisons stay with the standards. Tracks and campaigns are kept; the index lists only cards it has.
 */
export function roleScoped(data: CatalogReport, role: StandardRole): CatalogReport {
  const keep = (name: string) => {
    const card = data.scorecards[name];
    const own = scorecardRole(card);
    return own === role || (role === "standard" && own === null);
  };
  const names = Object.keys(data.scorecards).filter(keep);
  return {
    ...data,
    scorecards: Object.fromEntries(names.map(name => [name, data.scorecards[name]])),
    scores: Object.fromEntries(names.map(name => [name, data.scores[name] ?? {}])),
    repoRollup: data.repoRollup?.filter(name => names.includes(name)),
  };
}

/** The side of the report an item belongs to: an item with no role, or a mixed one, sits with the standards. */
export function sideOf(role: StandardRole | null | undefined): StandardRole {
  return role === "meta" ? "meta" : "standard";
}

/** The side a list route shows: `?role=meta` lists the meta-standards' items, anything else the standards'. */
export function listSide(route: Route): StandardRole {
  return route.query?.role === "meta" ? "meta" : "standard";
}

/** A track is a meta-standard track when every scorecard on it is a meta-standard. */
export function trackRole(D: ReportData, name: string): StandardRole | null {
  return collectionRole(Object.values(D.scorecards || {}).filter(card => (card.track || null) === name));
}

/** A campaign is a meta-standard campaign when every scorecard it includes is a meta-standard. */
export function campaignRole(D: ReportData, name: string): StandardRole | null {
  const campaign = (D.campaigns || {})[name];
  return collectionRole((campaign?.includes || []).map(item => (D.scorecards || {})[item.scorecard]));
}

/** A rubric judging part of the portal's model, such as rules or scorecards, is a meta-standard rubric. */
export function rubricRole(rubric: { kind?: string } | undefined, kinds?: ReportData["kinds"]): StandardRole | null {
  return kindRole(rubric?.kind, kinds);
}

/** The catalog kind of each entity id. */
export function kindsById(D: ReportData): Record<string, string> {
  const kinds: Record<string, string> = {};
  for (const [kind, ids] of Object.entries(D.catalog || {})) for (const id of ids) kinds[id] = kind;
  return kinds;
}

/** An assessment takes its rubric's role, or, without a rubric, its subject's kind. */
export function assessmentRole(D: ReportData, run: { rubricId?: string; subjectId?: string }, kinds = kindsById(D)): StandardRole | null {
  const rubric = run.rubricId ? D.rubrics?.[run.rubricId] : undefined;
  if (rubric) return rubricRole(rubric, D.kinds);
  return run.subjectId ? kindRole(kinds[run.subjectId], D.kinds) : null;
}

// Each snapshot's runs by id, built once: listing a side asks for every run's side in turn.
const RUNS = new WeakMap<object, Map<string, ReturnType<typeof assessmentIndex>["runs"][number]>>();
const KINDS = new WeakMap<object, Record<string, string>>();
function kindsOf(D: CatalogReport) {
  let kinds = KINDS.get(D);
  if (!kinds) KINDS.set(D, kinds = kindsById(D));
  return kinds;
}
function runsById(D: CatalogReport) {
  let runs = RUNS.get(D);
  if (!runs) RUNS.set(D, runs = new Map(assessmentIndex(D).runs.map(run => [run.id, run])));
  return runs;
}

/**
 * The side of its own list a track, campaign, rubric or assessment entity is on, so a link back to the
 * list lands where the item is listed. Null for other kinds and for reports with one side.
 */
export function listedSide(D: CatalogReport, id: string): StandardRole | null {
  if (!hasBothRoles(D)) return null;
  const detail = D.metaDetails[id];
  switch (detail?.kind) {
    case "Track": return sideOf(trackRole(D, detail.name));
    case "Campaign": return sideOf(campaignRole(D, detail.name));
    case "Rubric": return sideOf(rubricRole(D.rubrics?.[detail.name], D.kinds));
    case "Assessment": {
      const run = runsById(D).get(id);
      return sideOf(run ? assessmentRole(D, run, kindsOf(D)) : null);
    }
    default: return null;
  }
}

/**
 * The side of the catalog an entity's page links back to: its own item's side for a track, campaign,
 * rubric or assessment, else its kind's. Undefined for a report with one side.
 */
export function entitySide(D: CatalogReport, id: string, kind: string | undefined): StandardRole | undefined {
  if (!hasBothRoles(D)) return undefined;
  return (kind && kindList(kind, D.kinds) ? listedSide(D, id) : null) ?? sideOf(kindRole(kind, D.kinds));
}

/**
 * The entities of one kind that belong on one side of the catalog. Tracks, campaigns, rubrics and
 * assessments take their own item's side, so the meta-catalog counts only the meta ones, the same
 * items its link to their list shows; other kinds are on one side whole.
 */
export function idsOnSide(D: CatalogReport, kind: string, side: StandardRole | undefined): string[] {
  const ids = D.catalog[kind] || [];
  if (!side || !kindList(kind, D.kinds) || !hasBothRoles(D)) return ids;
  return ids.filter(id => (listedSide(D, id) ?? side) === side);
}

/**
 * The report as one side sees it: that side's scorecards and scores, and only the catalog kinds, and
 * the entities of them, that sit on that side. The overview counts the work from the standards' side,
 * so meta entities, such as rules and fields, never swell "entities rated"; the meta-standards'
 * progress is counted from theirs. A report with one side is returned whole.
 */
export function sideReport(D: CatalogReport, side: StandardRole): CatalogReport {
  if (!hasBothRoles(D)) return D;
  const scoped = roleScoped(D, side);
  const catalog: Record<string, string[]> = {};
  for (const kind of Object.keys(D.catalog || {})) {
    if ((kindRole(kind, D.kinds) ?? "standard") !== side) continue;
    catalog[kind] = idsOnSide(D, kind, side);
  }
  return { ...scoped, catalog };
}

/**
 * The report's summary with each entity's level taken from its own side: a work entity's weakest
 * level counts the standards only, and a model entity's the meta-standards. A meta-standard that
 * rates a work entity, such as the language profile's own card on Rust, sets no level for it, so
 * the Overview, the kind's list, its roster and the entity's header give one answer. Rows and check
 * totals stay the whole report's.
 */
export function sidedSummary(D: CatalogReport): Summary {
  const whole = summarize(D);
  if (!hasBothRoles(D)) return whole;
  const sides = { standard: summarize(roleScoped(D, "standard")), meta: summarize(roleScoped(D, "meta")) };
  const worst: Summary["worst"] = {};
  const worstState: Summary["worstState"] = new Map();
  const top = new Set<string>();
  for (const [kind, ids] of Object.entries(D.catalog || {})) {
    const own = sides[sideOf(kindRole(kind, D.kinds))];
    for (const id of ids) {
      if (own.worst[id]) worst[id] = own.worst[id];
      const state = own.worstState.get(id);
      if (state) worstState.set(id, state);
    }
  }
  for (const side of Object.values(sides)) for (const id of side.atTop) if (worst[id] && side === sides[sideOf(kindRole(whole.kindOf[id], D.kinds))]) top.add(id);
  return { ...whole, worst, worstState, atTop: [...top] };
}

/**
 * Whether a scorecard counts toward the levels of a kind's entities: with both roles in the report,
 * only a scorecard on the kind's own side does. The other side's, such as a meta-standard on
 * Language, is listed apart.
 */
export function countsFor(D: ReportData, kind: string, card: string): boolean {
  if (!hasBothRoles(D)) return true;
  return sideOf(scorecardRole(D.scorecards[card])) === sideOf(kindRole(kind, D.kinds));
}

/** The titles of the scorecards that rate a kind from the other side, which its levels leave out. */
export function setAsideFor(D: ReportData, kind: string): string[] {
  return Object.entries(D.scorecards || {})
    .filter(([name, card]) => targetKinds(card).includes(kind) && !D.comparisons?.[name] && !countsFor(D, kind, name))
    .map(([name, card]) => card.title || name);
}
