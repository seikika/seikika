import { checkOrganizationChildren } from "../data/organization-children.mjs";
import { readFileSync } from "node:fs";

import { assemble } from "./practices.mjs";

const path = process.env.SEIKIKA_ORG_REPORT_DATA;
const raw = path ? readFileSync(path) : null;
export const data = raw ? JSON.parse(raw.toString("utf8")) : null;
const card = data?.scorecards?.["repo-hygiene"];
const scores = data?.scores?.["repo-hygiene"] ?? {};
const ids = data?.catalog?.Repository ?? [];

if (data && (!card || !ids.length || new Set(ids).size !== ids.length ||
    Object.keys(scores).some((id) => !ids.includes(id)))) {
  throw new Error("Organization report needs the public repository inventory and its scores");
}

export const rows = ids.map((id: string) => {
  const entry = data.entityOverview?.[id];
  const score = scores[id];
  const repository = id.match(/^repository:(seikika\/[a-z0-9_.-]+)$/)?.[1];
  const url = `https://github.com/${repository}`;
  const revision = entry?.sourceUrl?.match(/\/tree\/([0-9a-f]{40})$/)?.[1];
  if (!repository || entry?.visibility !== "public" ||
      entry.repositoryUrl?.toLowerCase() !== url ||
      (entry.sourceUrl && entry.sourceUrl.toLowerCase() !== `${url}/tree/${revision}`) ||
      typeof entry.defaultBranch !== "string") {
    throw new Error("Organization report requires complete public GitHub repository data");
  }
  const summary = { name: repository, url, revision, branch: entry.defaultBranch };
  const fields = data.entities?.[id]?.fields;
  if (!revision || fields?.scanned !== true || entry.scanError || !score || score.level === "skipped") {
    return { ...summary, level: "Unavailable",
      error: String(entry.scanError || "No completed repository assessment at a recorded revision.") };
  }
  if (typeof entry.portalPresent !== "boolean") {
    throw new Error("Organization report needs the portal observation for each scanned repository");
  }

  const rules = Object.entries(card.rules).map(([key, rule]) => {
    const outcome = score.rules?.[key] ?? "unknown";
    if (outcome !== "pass" && outcome !== "fail" && outcome !== "unknown") {
      throw new Error("Organization report requires a result for every rule");
    }
    return {
      key,
      rule: rule as { title?: string; fix: string },
      outcome,
      evidence: Array.isArray(score.evidence?.[key]) ? score.evidence[key] : [],
    };
  });
  if (!["none", ...card.levels].includes(score.level)) {
    throw new Error("Organization report contains an invalid score level");
  }

  return {
    ...summary,
    portalPresent: entry.portalPresent,
    level: rules.some(r => r.outcome === "unknown") ? "Incomplete" : score.level === "none" ? "Below bronze" : score.level,
    rules,
    passed: rules.filter(({ outcome }) => outcome === "pass").length,
  };
});
const publicRepositories = new Set(rows.map(row => row.name));
if (data) checkOrganizationChildren(data, publicRepositories);
for (const id of data?.catalog?.Workflow ?? []) {
  const workflow = data.entities?.[id]?.fields;
  if (!workflow || workflow.visibility !== "public"
      || !publicRepositories.has(String(workflow.repository).toLowerCase())) {
    throw new Error("Organization workflows require public GitHub repository data");
  }
}

export const portfolio = assemble(data, rows, raw);
