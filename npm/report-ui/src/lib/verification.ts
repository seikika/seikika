import type { CatalogReport } from "../types";

// An opt-in presentation of the verifier's projection. Never derive a decision from a level.
export const decisionLabels = { pass: "Pass", fail: "Fail", unknown: "Unknown", not_applicable: "Exempt" } as const;
type Decision = keyof typeof decisionLabels;
type Fields = Record<string, unknown>;
const strings = (value: unknown): string[] => Array.isArray(value) ? value.filter(v => typeof v === "string") : [];

export function readDecision(fields?: Fields) {
  if (fields?.projection !== "seikika/assessment/v1") return;
  const value = (name: string) => typeof fields[name] === "string" ? fields[name] : "";
  const decision = value("decision") as Decision;
  if (!Object.hasOwn(decisionLabels, decision) || !value("subject") || !value("obligation") ||
      !value("clauseId") || !/^[0-9a-f]{64}$/.test(value("rosterDigest")) || !/^[0-9a-f]{64}$/.test(value("edition"))) return;
  return {
    decision, label: decisionLabels[decision], subject: value("subject"), clause: value("clauseId"),
    edition: value("edition"), obligation: value("obligation"), why: value("rationale"), fix: value("guidance"),
    selection: value("selection"), owner: value("exemptionOwner"), basis: value("basis"),
    reasons: strings(fields.reasons), observed: strings(fields.observed), contract: value("contract"),
    revision: value("revision"), signer: value("signer"), receipt: value("receiptDigest"),
    roster: value("rosterDigest"), profile: value("profile"), verifier: value("verifier"),
  };
}
export type Verification = NonNullable<ReturnType<typeof readDecision>>;

export function decisionFor(data: CatalogReport, id: string) {
  if (data.publicCatalog) return;
  return readDecision(data.entities?.[id]?.fields);
}

// Retain the ordinary catalog when a kind mixes schemas. Never combine different editions.
export function decisionGroups(data: CatalogReport, kind: string) {
  const ids = data.catalog?.[kind];
  if (!ids?.length || !decisionFor(data, ids[0])) return [];
  const groups = new Map<string, { rule: Verification; counts: Record<Decision, number> }>();
  for (const id of ids) {
    const rule = decisionFor(data, id);
    if (!rule) return [];
    const key = JSON.stringify([rule.clause, rule.edition, rule.roster]);
    const group = groups.get(key) ?? { rule, counts: { pass: 0, fail: 0, unknown: 0, not_applicable: 0 } };
    group.counts[rule.decision]++;
    groups.set(key, group);
  }
  return [...groups.values()];
}
