import type { RuleDef } from "../types";

export function basisOf(rule) {
  return (rule || {}).basis === "judged" ? "judged" : "measured";
}

export const buckets = ["fail","unknown","vacuous","waived","pass"] as const;
export type Bucket = typeof buckets[number];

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
