import { slicePage } from "./page";
import { modelPart, scorecardRole } from "@seikika/ui/standard-role";
import { buckets, classify, counts, type Bucket } from "./observations";
import { entityLabel } from "./subjects";
import type { ReportData, CatalogReport, RuleDef } from "../types";

export interface AssessmentCheck {
  rule: string;
  outcome: Bucket;
  definition?: RuleDef;
  evidence: string[];
}

/** Transpose the published meta-scores. Never infer quality from a work
 * pass rate, a missing test, or the absence of any scoring package. */
export function standardReviews(data: ReportData & Partial<Pick<CatalogReport,"metaDetails">>, target?: string) {
  const subjects = new Map<string,string>();
  for (const [kind,ids] of Object.entries(data.catalog)) {
    const part = modelPart(kind,data.kinds);
    if (part !== "rule" && part !== "scorecard") continue;
    for (const id of ids) if (!target || id === target) subjects.set(id,part);
  }
  const evaluators = Object.entries(data.scorecards).filter(([,card]) => scorecardRole(card) === "meta")
    .map(([name,card]) => ({name,card,pending:new Set(data.unassessed?.[name])}));
  return [...subjects].map(([id,part]) => {
    const totals = counts();
    const reviews = evaluators.flatMap(({name,card,pending}) => {
      const score = data.scores[name]?.[id];
      if (!score) return [];
      const checks: AssessmentCheck[] = [];
      let excluded = 0;
      for (const [rule,value] of Object.entries(score.rules ?? {})) {
        const definition = card.rules?.[rule];
        const outcome = score.level === "skipped" ? undefined : classify(value,pending.has(id),definition,score.evidence?.[rule]);
        if (!outcome) { excluded++; continue; }
        totals[outcome]++;
        totals.total++;
        const evidence = score.evidence?.[rule];
        const lines = Array.isArray(evidence) ? evidence : [evidence];
        checks.push({rule,outcome,definition,evidence:lines.filter((line): line is string => typeof line === "string" && line.length>0)});
      }
      checks.sort((a,b) => buckets.indexOf(a.outcome)-buckets.indexOf(b.outcome));
      return [{name,checks,excluded,level:score.level,pending:pending.has(id)}];
    });
    const label = entityLabel(data,id);
    const detail = data.metaDetails?.[id];
    const parent = detail?.kind === "Rule" ? detail.name : undefined;
    const description = parent ? data.scorecards[parent]?.title : undefined;
    const terms = [id,part,label,parent,description].join(" ").toLowerCase();
    return {id,part,label,terms,reviews,totals,parent,description};
  }).sort((a,b) => b.totals.fail-a.totals.fail || b.totals.unknown-a.totals.unknown ||
    b.totals.vacuous-a.totals.vacuous || a.id.localeCompare(b.id));
}
export type StandardReview = ReturnType<typeof standardReviews>[number];

/** Group only reviewed definitions in scope. A rule name can repeat across
 * scorecards. Keep both keys so links reopen exactly the counted group. */
export function recurringFailures(definitions: StandardReview[]) {
  const groups = new Map<string,{card:string;rule:string;total:number;failed:number}>();
  for (const item of definitions) for (const {name:card,checks} of item.reviews) {
    for (const {rule,outcome} of checks) {
      const key = JSON.stringify([card,rule]);
      const row = groups.get(key) ?? {card,rule,total:0,failed:0};
      row.total++;
      if (outcome === "fail") row.failed++;
      groups.set(key,row);
    }
  }
  return [...groups.values()].filter(v => v.failed > 1)
    .sort((a,b) => b.failed-a.failed || a.card.localeCompare(b.card) || a.rule.localeCompare(b.rule));
}

export function qualityIndex(all: StandardReview[]) {
  return {
    patterns: recurringFailures(all),
    rated: all.some(s => s.totals.total),
    groups: [
      { key:"", items:all },
      { key:"fail", items:all.filter(x => x.totals.fail) },
      { key:"missing", items:all.filter(x => x.totals.unknown || x.totals.vacuous) },
      { key:"unrated", items:all.filter(x => !x.totals.total) },
    ],
  };
}

/** Filters can overlap. Their totals describe the whole scope, before text search. */
export function qualityPage(index: ReturnType<typeof qualityIndex>,
  query: { q?: string; outcome?: string; page?: string; entity?: string }) {
  const { groups, patterns, rated } = index;
  const term = query.q?.trim().toLowerCase() ?? "";
  const selected = groups.find(g => g.key === (query.outcome ?? ""));
  const matches = selected?.items.filter(row => row.terms.includes(term)) ?? [];
  const { rows, ...pager } = slicePage(matches,15,query.page);
  return {
    ...pager, rated, patterns, matches: matches.length,
    filters: groups.map(({key,items}) => ({ key, total:items.length })),
    item: query.entity ? groups[0].items.find(row => row.id === query.entity) : undefined,
    rows: rows.map(({id,label,totals}) => ({id,label,totals})),
  };
}

// Follow only published relationships. A rubric name alone cannot identify
// which assessment concerns this definition. Multiple edges can refer to one run.
export function qualityDetail(data: CatalogReport, item: StandardReview) {
  const edges = data.entities?.[item.id]?.relations?.in ?? [];
  const assessments = [...new Set(edges.map(edge => edge.from))].flatMap(id => {
    if (data.metaDetails?.[id]?.kind !== "Assessment") return [];
    const fields = data.entities?.[id]?.fields;
    const label = typeof fields?.rubric === "string" ? fields.rubric : id;
    const failing = Array.isArray(fields?.failing) ? fields.failing : [];
    const verdict = typeof fields?.verdict === "string" ? fields.verdict : "";
    return [{id,label,failing,verdict,at:typeof fields?.at === "string" ? fields.at : ""}];
  });
  const parent = item.parent && Object.keys(data.metaDetails ?? {}).find(id => {
    const detail = data.metaDetails[id];
    return detail.kind === "Scorecard" && detail.name === item.parent;
  });
  const reviews = item.reviews.map(review => {
    const checks = review.checks.map(check => ({
      ...check,
      // Matching evidence indicates overlap, not which assessment decided a check.
      related: check.outcome === "fail" ? assessments.filter(run =>
        check.evidence.some(line => run.failing.includes(line))) : [],
    }));
    const failed = checks.filter(check => check.outcome === "fail");
    const shared = failed.length > 1 ? [...new Set(failed[0].evidence)].filter(line =>
      failed.every(c => c.evidence.includes(line))) : [];
    return { ...review, checks, shared };
  });
  return { parent, assessments, reviews };
}
