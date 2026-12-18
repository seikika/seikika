import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const sourceRoot = fileURLToPath(new URL("../../../../", import.meta.url));
const read = (root, path) => readFileSync(resolve(root, path), "utf8");

export function openFgaEdition(root = sourceRoot) {
  const report = JSON.parse(read(root, "npm/report-ui/fixtures/openfga.json"));
  const rules = parse(read(root, "packages/github-actions/fragments/github-actions.yaml"));
  const advice = rules.scorecards.flatMap(s => s.rules).find(r => r.name === "zizmor-clean");
  const rule = report.scorecards["ci-security"].rules["zizmor-clean"];
  if (rule.check !== advice.check || rule.level !== advice.level) throw new Error("Refresh the OpenFGA example before updating its guidance");
  rule.fix = advice.fix;
  rule.rationale = advice.rationale;
  report.editionNote = "OpenFGA v1.23.0 · Historical example with updated repair guidance. Live CI history was skipped. Comparisons use the recorded evidence.";
  // Same source revision as examples/openfga-portal/fetch.sh. A reading
  // path explains one branch and never adds dependencies to the catalog.
  const revision = read(root, "examples/openfga-portal/fetch.sh").match(/^COMMIT=([a-f0-9]{40})$/m)?.[1];
  const source = "https://github.com/openfga/openfga/blob/" + revision + "/";
  report.readingPath = JSON.parse(read(root, "npm/report-ui/fixtures/openfga-reading-path.json"));
  for (const step of report.readingPath.steps) {
    const path = report.entities[step.id]?.fields?.path;
    if (!path || !step.url.startsWith(source + path + "#")) throw new Error("Refresh the OpenFGA reading path");
  }
  return report;
}

export function standalone(report, root = sourceRoot) {
  const dist = "crates/seikika-cli/report-dist/";
  const data = JSON.stringify(report).replaceAll("<", "\\u003c");
  const script = read(root, dist + "seikika-report.js");
  return read(root, dist + "report.html").replace(/\/\*(CLIENT|DATA)\*\//g, (_, part) => part === "DATA" ? data : script);
}
