import results from "../../.generated/scores.json";
import catalog from "../data/standards.json";

type Evidence = {
  standard: string;
  languages: string[];
  source: string;
  prompt: string;
  command?: string;
  package?: { name: string; source: string; install: string };
};

const entries = new Map<string, Evidence>(
  catalog.map((entry) => [entry.id, entry]),
);
const checks = [
  {
    id: "scope",
    label: "Defined scope",
    evidence: (entry: Evidence) =>
      [entry.standard, ...entry.languages].join(" · "),
  },
  {
    id: "upstream",
    label: "Upstream reference",
    evidence: (entry: Evidence) => entry.source,
  },
  {
    id: "guidance",
    label: "Agent prompt",
    evidence: (entry: Evidence) => entry.prompt,
  },
  {
    id: "invocation",
    label: "Tool command",
    evidence: (entry: Evidence) =>
      entry.command || "No tool command is listed.",
  },
  {
    id: "integration",
    label: "Seikika package",
    evidence: (entry: Evidence) =>
      entry.package
        ? [
            entry.package.name,
            entry.package.source,
            entry.package.install,
          ].join(" · ")
        : "No Seikika package is listed.",
  },
];
const scores: Record<string, { level: string; rules: Record<string, string> }> =
  results;

/** Return Seikika's verdict and the catalog fields that were assessed. */
export function scoreFor(id: string) {
  const entry = entries.get(id);
  const result = scores["standard:" + id];
  if (!entry || !result) throw new Error("Missing adoption score for " + id);
  const rules = checks.map(({ id, label, evidence }) => ({
    id,
    label,
    passed: result.rules[id] === "pass",
    evidence: evidence(entry),
  }));
  return {
    level: result.level,
    passed: rules.filter((rule) => rule.passed).length,
    total: rules.length,
    rules,
  };
}
