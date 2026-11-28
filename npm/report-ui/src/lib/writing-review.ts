import type { ReportData, ReportEntity } from "../types";

export const writingLabels = {
  pass: "Fresh pass", fail: "Fresh failure", unsure: "Fresh, unsure",
  stale: "Stale", missing: "Missing", unknown: "Status unavailable",
};

export function writingState(fields?: ReportEntity["fields"]): keyof typeof writingLabels | undefined {
  if (fields?.writingApplicable !== true) return;
  const state = fields.writingReviewState;
  if (state === "missing" || state === "stale") return state;
  const verdict = fields.writingVerdict;
  if (state === "fresh" && (verdict === "pass" || verdict === "fail" || verdict === "unsure")) return verdict;
  return "unknown";
}

export function writingCoverage(data: ReportData, rubricId: string) {
  const rubric = data.rubrics?.[rubricId];
  if (rubric?.name !== "writing-quality") return;
  const source = data.entitySources?.[rubricId]?.source ?? "local";
  const counts = { pass: 0, fail: 0, unsure: 0, stale: 0, missing: 0, unknown: 0 };
  let eligible = 0;
  let unavailable = 0;
  for (const id of data.catalog[rubric.kind] ?? []) {
    const primary = (data.entitySources?.[id]?.source ?? "local") === source;
    const observation = data.entityObservations?.[id]?.find(item => item.source === source);
    if (!primary && !observation) continue;
    const fields = (primary ? data.entities?.[id] : observation?.detail)?.fields;
    if (typeof fields?.writingApplicable !== "boolean") { unavailable++; continue; }
    const state = writingState(fields);
    if (state) { counts[state]++; eligible++; }
  }
  return { counts, eligible, unavailable };
}
