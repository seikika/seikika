import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const sourceRoot = fileURLToPath(new URL("../../../../", import.meta.url));
const read = (root, path) => readFileSync(resolve(root, path), "utf8");

export function openFgaEdition(root = sourceRoot) {
  const report = JSON.parse(read(root, "npm/report-ui/fixtures/openfga.json"));
  const source = parse(read(root, "packages/github-actions/fragments/github-actions.yaml"));
  const advice = source.scorecards.flatMap(s => s.rules).find(r => r.name === "zizmor-clean");
  const rule = report.scorecards["ci-security"].rules["zizmor-clean"];
  if (rule.check !== advice.check || rule.level !== advice.level) throw new Error("Refresh the OpenFGA example before updating its guidance");
  rule.fix = advice.fix;
  rule.rationale = advice.rationale;
  report.editionNote = "OpenFGA v1.23.0 · Historical example with updated repair guidance. Live CI history was skipped. Comparisons use the recorded evidence.";
  return report;
}

export function standalone(report, root = sourceRoot) {
  const dist = "crates/seikika-cli/report-dist/";
  const data = JSON.stringify(report).replaceAll("<", "\\u003c");
  const script = read(root, dist + "seikika-report.js");
  return read(root, dist + "report.html").replace(/\/\*(CLIENT|DATA)\*\//g, (_, part) => part === "DATA" ? data : script);
}
