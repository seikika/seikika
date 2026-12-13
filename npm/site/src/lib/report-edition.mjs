import { readFileSync } from "node:fs";
import { parse } from "yaml";

const root = new URL("../../../../", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8");

export function openFgaEdition() {
  const report = JSON.parse(read("npm/report-ui/fixtures/openfga.json"));
  const source = parse(read("packages/github-actions/fragments/github-actions.yaml"));
  const advice = source.scorecards.flatMap(s => s.rules).find(r => r.name === "zizmor-clean");
  const rule = report.scorecards["ci-security"].rules["zizmor-clean"];
  if (rule.check !== advice.check || rule.level !== advice.level) throw new Error("Refresh the OpenFGA example before updating its guidance");
  rule.fix = advice.fix;
  rule.rationale = advice.rationale;
  report.editionNote = "OpenFGA v1.23.0 · Historical example with updated repair guidance. Live CI history was skipped. Comparisons use the recorded evidence.";
  return report;
}

export function standalone(report) {
  const dist = "crates/seikika-cli/report-dist/";
  const data = JSON.stringify(report).replaceAll("<", "\\u003c");
  const script = read(dist + "seikika-report.js");
  return read(dist + "report.html").replace(/\/\*(CLIENT|DATA)\*\//g, (_, part) => part === "DATA" ? data : script);
}
