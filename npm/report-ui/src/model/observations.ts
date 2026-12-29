import type { RuleDef } from "../types";

export function basisOf(rule) {
  return (rule || {}).basis === "judged" ? "judged" : "measured";
}

/** A judged rule whose only evidence is that no assessment exists has not failed a review. */
export function noReviewYet(rule: { basis?: string } | null | undefined, items: readonly unknown[]): boolean {
  if (basisOf(rule) !== "judged" || !items.length) return false;
  return items.every(s => {
    const t = String(s).trim().toLowerCase();
    return t.indexOf("not assessed") === 0 || t.indexOf("not reviewed") === 0 || t.indexOf("no current assessment") === 0 || t.indexOf("no current review") === 0;
  });
}

export const buckets = ["fail","unknown","vacuous","waived","pass"] as const;
export type Bucket = typeof buckets[number];

/** `evidence` is what the rule says about this entity. Without it, a review that nobody has done counts as a failure. */
export function classify(result: string, unassessed: boolean, rule?: RuleDef, evidence?: unknown): Bucket | undefined {
  if (result === "fail" && noReviewYet(rule, evidence == null ? [] : Array.isArray(evidence) ? evidence : [evidence])) return "vacuous";
  if (result === "unknown" || result === "fail") return result;
  if (result !== "pass" && result !== "waived") return;
  if (unassessed && basisOf(rule) === "judged") return "vacuous";
  return result;
}

export function counts() {
  return { pass: 0, fail: 0, unknown: 0, vacuous: 0, waived: 0, total: 0 };
}

export type Breakdown = ReturnType<typeof counts>;
