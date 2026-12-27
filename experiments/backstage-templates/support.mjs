#!/usr/bin/env node
// Says how many of the templates that Backstage completes run in Seikika as they are, how many need a
// change of settings or form, and how many need something that is not supported.
//
//   node support.mjs --imported FILE --compared FILE [--json FILE]
//
// --imported is what `cargo run --release -p seikika-scaffold --example import_corpus` writes, and
// --compared is what compare.mjs writes for the Seikika arm with --engine-only.

import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const LEVELS = ["unchanged", "edit", "unsupported", "different"];

/** Each counted template's level. A template whose result differs from Backstage's is `different`. */
export function support(imported, cases) {
  const rows = new Map(imported.map((row) => [row.id, row]));
  const templates = new Map();
  for (const c of cases) {
    if (c.backstage !== "ok") continue;
    const at = templates.get(c.id) ?? { id: c.id, repo: c.repo, same: true };
    at.same &&= c.verdict === "same";
    templates.set(c.id, at);
  }
  const counted = [...templates.values()].map(({ id, repo, same }) => {
    const row = rows.get(id);
    const imports = row && !row.refused && !row.invalid && !row.minimal && !row.full;
    return { id, repo, level: same && imports ? row.status : same && row ? "unsupported" : "different" };
  });
  const repositories = Map.groupBy(counted, (t) => t.repo);
  const share = (level) => [...repositories.values()]
    .reduce((sum, own) => sum + own.filter((t) => t.level === level).length / own.length, 0) / (repositories.size || 1);
  return {
    templates: counted.length,
    repositories: repositories.size,
    levels: Object.fromEntries(LEVELS.map((level) => [level, {
      templates: counted.filter((t) => t.level === level).length, repositoryWeighted: share(level),
    }])),
  };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { values } = parseArgs({ options: { imported: { type: "string" }, compared: { type: "string" }, json: { type: "string" } } });
  const read = (path) => JSON.parse(readFileSync(path, "utf8"));
  const result = support(read(values.imported), read(values.compared).cases);
  if (values.json) writeFileSync(values.json, `${JSON.stringify(result, null, 2)}\n`);
  console.log(`${result.templates} templates that Backstage completes, in ${result.repositories} repositories`);
  for (const [level, { templates, repositoryWeighted }] of Object.entries(result.levels))
    console.log(`  ${level}: ${templates} (${(100 * repositoryWeighted).toFixed(1)}% weighted by repository)`);
}
