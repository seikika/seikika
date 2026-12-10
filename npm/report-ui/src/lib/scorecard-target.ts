import type { ReportData, ScorecardDef } from "../types";
import { kindTitle } from "./kind-title";

/** Concrete kinds eligible for a scorecard, including reports produced before traits. */
export function targetKinds(card?: ScorecardDef): string[] {
  return card?.targetKinds ?? (card?.kind ? [card.kind] : []);
}

/** Authored name of the rule's subject, for headings, search and screen readers. */
export function targetTitle(data: ReportData, card: ScorecardDef): string {
  return card.trait ? `${card.trait} trait` : kindTitle(data, card.kind);
}
