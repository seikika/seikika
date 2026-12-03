import { scorecardRole, type StandardRole } from "@seikika/ui/standard-role";
import type { CatalogReport } from "../types";

/** Whether a report has both standards and meta-standards, so the two get separate pages. */
export function hasBothRoles(data: CatalogReport): boolean {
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
