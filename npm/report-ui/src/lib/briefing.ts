import type { ReportData, RuleDef } from "../types";
import { basisOf } from "./basis";
import { hrefTo } from "./nav";

export const labels = {
  fail: "Failed", unknown: "Not run", vacuous: "Not assessed", waived: "Waived", pass: "Passed",
};
export type Bucket = keyof typeof labels;
export const buckets = Object.keys(labels) as Bucket[];

export function classify(result: string, unassessed: boolean, rule?: RuleDef): Bucket | undefined {
  if (result === "unknown" || result === "fail") return result;
  if (result !== "pass" && result !== "waived") return;
  if (unassessed && basisOf(rule) === "judged") return "vacuous";
  return result;
}

export function counts() {
  return { pass: 0, fail: 0, unknown: 0, vacuous: 0, waived: 0, total: 0 };
}

export type Breakdown = ReturnType<typeof counts>;
export interface CardRow { name: string; counts: Breakdown }

// Rank by volume. The highest rate or the most severe finding may be elsewhere.
export function briefing(cards: CardRow[]) {
  const rows = cards.filter(r => r.counts.total).sort((a, b) => {
    for (const key of buckets) {
      const difference = b.counts[key] - a.counts[key];
      if (difference) return difference;
    }
    return a.name.localeCompare(b.name);
  });
  const sum = counts();
  for (const row of rows) {
    for (const key of buckets) sum[key] += row.counts[key];
    sum.total += row.counts.total;
  }
  const columns = buckets.filter(key => sum[key]);
  const first = columns[0];
  return { rows, sum, columns, first, lead: rows[0] };
}
export type Brief = ReturnType<typeof briefing>;

// Resolve only the requested cell. No per-entity copies in the default overview.
export function byRule(data: ReportData, name: string, bucket: Bucket) {
  const unassessed = new Set(data.unassessed?.[name]);
  const rules = data.scorecards[name].rules;
  const groups = new Map<string, string[]>();
  for (const [id, score] of Object.entries(data.scores?.[name] ?? {})) {
    if (score.level === "skipped") continue;
    for (const [rule, outcome] of Object.entries(score.rules ?? {})) {
      if (classify(outcome, unassessed.has(id), rules?.[rule]) !== bucket) continue;
      if (!groups.has(rule)) groups.set(rule, []);
      groups.get(rule)!.push(id);
    }
  }
  return [...groups].sort(([a, x], [b, y]) => y.length - x.length || a.localeCompare(b));
}

/** Count item reviews once per card. One pending review may affect several
 * rules. A skipped item cannot create review work in this population. */
export function pendingReviews(data: ReportData, rows: CardRow[]) {
  let pending = 0;
  let skipped = 0;
  for (const {name} of rows) {
    for (const id of new Set(data.unassessed?.[name])) {
      const score = data.scores[name]?.[id];
      if (!score) continue;
      if (score.level === "skipped") skipped++;
      else pending++;
    }
  }
  return {pending, skipped};
}

/** Tally just the selected rule, with the same eligibility and judgment
 * semantics as the brief. A card with several rules has a different total. */
export function rulePopulation(data: ReportData, name: string, rule: string) {
  const result = counts();
  const unassessed = new Set(data.unassessed?.[name]);
  const def = data.scorecards[name].rules?.[rule];
  let excluded = 0;
  for (const [id,score] of Object.entries(data.scores[name] ?? {})) {
    const key = score.level === "skipped" ? undefined : classify(score.rules?.[rule],unassessed.has(id),def);
    if (!key) {
      excluded++;
      continue;
    }
    result[key]++;
    result.total++;
  }
  return {result, excluded};
}

export function mapRoute({scope,role,q}: {scope?:string; role?:string; q?:string}, card?: string, outcome?: Bucket, rule?: string, page = 1, entity?: string) {
  const params = new URLSearchParams({ view: "outcomes" });
  if (scope !== undefined) params.set("scope", scope);
  if (role === "meta") params.set("role", "meta");
  if (q && !entity) params.set("q", q);
  if (outcome) params.set("outcome", outcome);
  if (card && outcome) {
    params.set("card", card);
    if (rule) params.set("rule", rule);
    if (rule && entity) params.set("entity", entity);
    if (page > 1) params.set("page", String(page));
  }
  return "overview?" + params;
}

export function mapHref(...params: Parameters<typeof mapRoute>) {
  return hrefTo(mapRoute(...params));
}
