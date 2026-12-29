#!/usr/bin/env node
// Compares two result directories of the same form and says, for each case, whether the runner under
// test did what Backstage did. The metric is defined in README.md, under "The registered metric".
//
//   node compare.mjs --backstage DIR --seikika DIR --corpus FILE --half dev [--json FILE] [--list]

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual, parseArgs } from "node:util";

/** Backstage results that say nothing about the template: the case is left out for both arms. */
const EXCLUDED = new Set(["needs-source", "inputs-failed", "harness", "not-run"]);

const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

/** The first place where two JSON values differ. The order of an object's keys does not matter. */
export function firstDifference(a, b, path = "") {
  if (Array.isArray(a) && Array.isArray(b)) {
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      if (i >= a.length || i >= b.length) return { path: `${path}[${i}]`, backstage: a[i], seikika: b[i] };
      const found = firstDifference(a[i], b[i], `${path}[${i}]`);
      if (found) return found;
    }
    return undefined;
  }
  if (isObject(a) && isObject(b)) {
    for (const key of [...new Set([...Object.keys(a), ...Object.keys(b)])].sort()) {
      const found = firstDifference(a[key], b[key], path ? `${path}.${key}` : key);
      if (found) return found;
    }
    return undefined;
  }
  return isDeepStrictEqual(a, b) ? undefined : { path, backstage: a, seikika: b };
}

function filesDiffer(expected, actual) {
  const other = new Map((actual ?? []).map((f) => [f.path, f]));
  for (const file of expected ?? []) {
    const found = other.get(file.path);
    if (!found) return { kind: "missing-file", path: file.path, backstage: file };
    if ((file.link ?? null) !== (found.link ?? null)) return { kind: "link", path: file.path, backstage: file, seikika: found };
    if (Boolean(file.deleted) !== Boolean(found.deleted)) return { kind: "deleted", path: file.path, backstage: file, seikika: found };
    if (file.sha256 !== found.sha256) return { kind: "content", path: file.path, backstage: file, seikika: found };
    if (file.mode !== found.mode) return { kind: "mode", path: file.path, backstage: file, seikika: found };
    other.delete(file.path);
  }
  const [extra] = other.values();
  return extra ? { kind: "extra-file", path: extra.path, seikika: extra } : undefined;
}

const name = (operation) => operation && { step: operation.step, action: operation.action };

/** Compare one case. The order of the checks decides which difference is reported first. */
export function compareCase(backstage, seikika) {
  const different = (category, difference = {}) => ({ verdict: "different", category, difference });
  if (EXCLUDED.has(backstage.status)) return { verdict: "excluded", category: backstage.status };
  if (!seikika) return different("missing-result");
  if (backstage.status !== "ok")
    return seikika.status === "ok"
      ? different("accepts-what-backstage-rejects", { backstage: backstage.status, error: backstage.error })
      : { verdict: "same", category: "neither-succeeds" };
  if (seikika.status === "unsupported") return different("unsupported", { reasons: seikika.reasons ?? [] });
  if (seikika.status !== "ok") return different(`status:${seikika.status}`, { error: seikika.error });

  const steps = (r) => (r.steps ?? []).map(({ id, action, status }) => ({ id, action, status }));
  const step = firstDifference(steps(backstage), steps(seikika), "steps");
  if (step) return different("steps", step);

  const workspace = filesDiffer(backstage.workspace, seikika.workspace);
  if (workspace) return different(`workspace:${workspace.kind}`, workspace);

  const operations = seikika.operations ?? [];
  for (let i = 0; i < Math.max(backstage.operations.length, operations.length); i++) {
    const [a, b] = [backstage.operations[i], operations[i]];
    if (!isDeepStrictEqual(name(a), name(b))) return different("operation:sequence", { index: i, backstage: name(a), seikika: name(b) });
    const input = firstDifference(a.input, b.input, "input");
    if (input) return different("operation:input", { ...name(a), ...input });
    // Backstage names no files for an action that is not installed here, so there is nothing to compare.
    const files = a.files === undefined ? undefined : filesDiffer(a.files, b.files);
    if (files) return different(`operation:files:${files.kind}`, { ...name(a), ...files });
  }

  const output = firstDifference(backstage.output, seikika.output, "output");
  return output ? different("output", output) : { verdict: "same", category: "same" };
}

const share = (same, total) => ({ same, total, share: total ? same / total : null });
const count = (rows, key) => {
  const out = {};
  for (const row of rows) out[key(row)] = (out[key(row)] ?? 0) + 1;
  return Object.fromEntries(Object.entries(out).sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)));
};

/** Summarize compared cases: rows of { id, set, repo, actions, verdict, category }. */
export function summarize(rows) {
  const comparable = rows.filter((r) => r.verdict !== "excluded" && r.backstage === "ok");
  const templates = new Map();
  for (const row of comparable) {
    const entry = templates.get(row.id) ?? { id: row.id, repo: row.repo, actions: row.actions, same: true };
    entry.same &&= row.verdict === "same";
    templates.set(row.id, entry);
  }
  const all = [...templates.values()];
  const repositories = new Map();
  for (const t of all) repositories.set(t.repo, [...(repositories.get(t.repo) ?? []), t.same]);
  const weights = [...repositories.values()].map((v) => v.filter(Boolean).length / v.length);
  const actions = {};
  for (const t of all)
    for (const action of new Set(t.actions)) {
      const row = (actions[action] ??= { same: 0, total: 0 });
      row.total++;
      if (t.same) row.same++;
    }
  const rejected = rows.filter((r) => r.verdict !== "excluded" && r.backstage !== "ok");
  return {
    repositoryWeighted: { repositories: weights.length, share: weights.length ? weights.reduce((a, b) => a + b, 0) / weights.length : null },
    templates: share(all.filter((t) => t.same).length, all.length),
    cases: share(comparable.filter((r) => r.verdict === "same").length, comparable.length),
    categories: count(comparable, (r) => r.category),
    backstageDidNotSucceed: { ...share(rejected.filter((r) => r.verdict === "same").length, rejected.length), categories: count(rejected, (r) => `${r.backstage}: ${r.category}`) },
    excluded: count(rows.filter((r) => r.verdict === "excluded"), (r) => r.category),
    perRepository: Object.fromEntries([...repositories].sort(([a], [b]) => (a < b ? -1 : 1)).map(([repo, v]) => [repo, { same: v.filter(Boolean).length, total: v.length }])),
    perTemplate: Object.fromEntries(all.map((t) => [t.id, t.same])),
    actions: Object.fromEntries(Object.entries(actions).sort((a, b) => b[1].total - a[1].total || (a[0] < b[0] ? -1 : 1))),
  };
}

/** Counts that say how the held half went without saying what went wrong in any template. */
export function withoutDetails({ repositoryWeighted, templates, cases, backstageDidNotSucceed, excluded }) {
  const { same, total, share: part } = backstageDidNotSucceed;
  return { repositoryWeighted, templates, cases, backstageDidNotSucceed: { same, total, share: part }, excluded };
}

function main() {
  const { values: args } = parseArgs({
    options: {
      backstage: { type: "string" },
      seikika: { type: "string" },
      corpus: { type: "string" },
      half: { type: "string" },
      json: { type: "string" },
      list: { type: "boolean", default: false },
      "after-freeze": { type: "boolean", default: false },
    },
  });
  if (!["dev", "held"].includes(args.half)) throw new Error("name the half to compare: --half dev or held");
  const corpus = new Map(JSON.parse(readFileSync(args.corpus, "utf8")).filter((t) => t.half === args.half).map((t) => [t.id, t]));
  const read = (directory, file) => {
    const path = join(directory, "cases", file);
    return existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : undefined;
  };
  const rows = [];
  for (const [id, template] of corpus)
    for (const set of ["minimal", "full"]) {
      const file = `${id}.${set}.json`;
      // A case that the Backstage arm has not run is counted as excluded, so an unfinished run shows.
      const backstage = read(args.backstage, file) ?? { status: "not-run", steps: [] };
      const actions = backstage.steps.map((s) => String(s.action));
      rows.push({ id, set, repo: template.repo, path: template.path, backstage: backstage.status, actions, ...compareCase(backstage, read(args.seikika, file)) });
    }
  const full = summarize(rows);
  const open = args.half === "dev" || args["after-freeze"];
  const summary = { half: args.half, ...(open ? full : withoutDetails(full)) };
  if (args.json) writeFileSync(args.json, `${JSON.stringify({ summary, ...(open ? { cases: rows } : {}) }, null, 1)}\n`);
  const { perRepository: _repositories, perTemplate: _templates, ...printed } = summary;
  console.log(JSON.stringify(printed, null, 1));
  if (args.list && open)
    for (const r of rows.filter((r) => r.verdict === "different")) console.log(`${r.id}.${r.set}  ${r.category}  ${r.repo}/${r.path}  ${JSON.stringify(r.difference).slice(0, 300)}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main();
