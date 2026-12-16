// A publication adapter. Keep study judgments tied to the build that was reviewed.
import { parse } from "yaml";
import { readFileSync } from "node:fs";
const base = new URL("../../../../docs/audits/evidence/portfolio-2026-12-13/", import.meta.url);
const read = file => JSON.parse(readFileSync(new URL(file + ".json", base), "utf8"));

// The historical example reversed the regression caught by a negative
// test. Correct that explanation only when the actual check still matches.
// Keep archived scores and the object passed in by the publisher intact.
function correctExplanation(report) {
  const card = report.scorecards?.["meta-rule"];
  const name = "pins-both-outcomes";
  const original = card?.rules?.[name];
  if (!original?.rationale?.includes("pin only failing can start passing everything")) return report;
  const file = new URL("../../../../packages/meta-scoring/fragments/catalog.yaml",import.meta.url);
  const current = parse(readFileSync(file,"utf8")).scorecards
    .find(c => c.name === "meta-rule")?.rules.find(r => r.name === name);
  if (!current || current.check !== original.check || current.level !== original.level) return report;
  const rationale = "Publisher correction · " + current.rationale;
  const rules = { ...card.rules, [name]: { ...original, rationale } };
  return { ...report, scorecards:{ ...report.scorecards, "meta-rule":{...card,rules} } };
}

export function withStudy(input) {
  const report = correctExplanation(input);
  if (report.portalName !== "seikika" || report.publicCatalog || report.viewer) return report;
  const before = read("baseline").current.reviews;
  const after = read("quality").current.reviews;
  const tasks = after.flatMap(review => Object.values(review.tasks));
  const keys = [...readFileSync(new URL("rubric.md", base), "utf8").matchAll(/^\| ([UJ]\d+) \| ([^|]+)/gm)];
  const verdicts = ["design-panel", "experience-quality", "product-excellence"].map((file,i) => ({
    name: ["Design comparison", "Experience quality", "Product excellence"][i], status: read(file).status,
  }));
  const median = (panel, key) => panel.map(review => review.ratings[key][0]).sort((a,b) => a-b)[1];
  const roster = report.scores["maintainer-decision-coverage"];
  const backlog = roster && Object.keys(roster).filter(id =>
    /^doc:docs\/decisions\/D[0-9A-Z]+\.md$/.test(id) && roster[id].level === "skipped")
    .map(id => ({ id, title: report.entities?.[id]?.fields?.title || id }));
  const trials = {};
  for (const id of report.catalog?.Skill ?? []) {
    const state = report.entities?.[id]?.fields?.trialState;
    if (["untested", "stale", "unresolved", "demonstrated"].includes(state)) trials[state] = (trials[state] || 0) + 1;
  }
  const readingPath = {
    title: "How does a rule reach this report?",
    attribution: "Seikika reading guide · Four responsibilities",
    steps: [
      {id:"crate:seikika-model",title:"Define a standard",
        note:"Which items does it cover? The model loads the manifest and checks its references."},
      {id:"crate:seikika-connector-workspace",title:"Collect observations",
        note:"A workspace connector can read a document or a package. A missing observation limits what the report can say."},
      {id:"crate:seikika-expr",title:"Evaluate a condition",
        note:"The expression library checks a rule against the supplied facts. That result cannot establish whether the rule was worth writing."},
      {id:"crate:seikika-cli",title:"Publish the report",
        note:"The command line combines the results into a snapshot you can read and share without a server."},
    ],
  };
  return { ...report, readingPath: report.readingPath ?? readingPath,
    editionNote: report.editionNote ?? "Source revision and run exclusions are unavailable in this edition. Check for missing evidence before comparing reports.",
    readerEvidence: {
    name: "Report navigation · 13 December 2026 · OpenFGA #10 and Seikika #22. Historical assessment before the follow-up repairs.",
    audience: "Two panels of three agents simulated an executive, platform lead, maintainer and first-time visitor. Each attempted six tasks.",
    attempts: tasks.length, successes: tasks.filter(([result]) => result === "success").length,
    verdicts, dimensions: keys.map(([,key,label]) => ({ label: label.trim(), before: median(before,key), after: median(after,key) })),
    evidence: "https://github.com/seikika/seikika/blob/6feb8e35/docs/audits/portfolio-2026-12-13.md",
    cautions: "The panels completed 13 and 18 of 18 tasks. Data also changed between panels. Three major findings, inconsistent labels and crowded screens blocked approval. Readers could decline a comparison without importing a file. The study cannot establish adoption or time saved by people.",
    trials,
    backlog: roster && Object.values(roster).some(x => x.rules?.disposition) ? backlog : undefined,
  } };
}
