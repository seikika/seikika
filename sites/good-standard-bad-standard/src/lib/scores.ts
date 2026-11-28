import results from "../../.generated/scores.json";

export type Rule = {
  id: string;
  label: string;
  passed: boolean;
  status: "verified" | "contrary" | "unknown";
  evidence: string;
  question: string;
  contributionUrl: string;
  kind?: string;
  source?: string;
  reviewedOn?: string;
  tests?: { harness: string; source: string; result: string }[];
};
export type StandardScore = {
  rubricVersion: number;
  reviewedOn: string;
  level: string;
  passed: number;
  total: number;
  unknown: number;
  contrary: number;
  rules: Rule[];
};

const scores = results as Record<string, StandardScore>;

export function scoreFor(id: string): StandardScore {
  const score = scores[id];
  if (!score) throw new Error("Missing standard evidence score for " + id);
  return score;
}
