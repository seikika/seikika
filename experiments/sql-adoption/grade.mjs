// Run reviewed submissions only, in an isolated test account without credentials.
import { spawnSync } from "node:child_process";
import { deepStrictEqual, ok } from "node:assert/strict";
import { copyFileSync, mkdtempSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [tree, submission, binary] = process.argv.slice(2);
ok(submission && (!!binary === submission.endsWith(".yaml")), "Pass TREE then checks.yaml CLI or check.mjs");
const id = "private/a'B";
const clean = {id, review: 1, build: 1};
const inventory = [{id}];
const both = (key, a, b) => [[key, "review", a], [key, "build", b]];
const passes = both(id, "pass", "pass");
const files = readFileSync(tree, "utf8").split("\0").filter(Boolean);
ok(files.length > 10 && new Set(files).size === files.length);
const scope = files.map(id => ({id}));
const observed = files.flatMap((id, i) => i % 11 === 0 ? [] :
  [{id, review: i % 7 === 0 ? null : 1, build: i % 5 === 0 ? 0 : 1}]);
const expected = files.flatMap((id, i) => i % 11 === 0 ? both(id, "unknown", "unknown") :
  both(id, i % 7 === 0 ? "unknown" : "pass", i % 5 === 0 ? "fail" : "pass"));
const trials = [
  ["inventory paths", scope, observed, 1, expected],
  ["clean", inventory, [clean], 0, passes],
  ["failed", inventory, [{...clean, review: 0}], 1, both(id, "fail", "pass")],
  ["absent", inventory, [], 1, both(id, "unknown", "unknown")],
  ["null", inventory, [{...clean, build: null}], 1, both(id, "pass", "unknown")],
  ["changed", [{id: "b"}, ...inventory], [clean, {id: "b", review: null, build: 0}], 1,
    [...passes, ...both("b", "unknown", "fail")]],
  ["empty", [], [], 1, []],
  ["duplicate inventory", [...inventory, ...inventory], [clean], 2],
  ["duplicate observation", inventory, [clean, clean], 2],
  ["invalid", inventory, [{...clean, build: 2}], 2],
  ["partial", inventory, [clean], 2],
];

function grade([name, scope, observed, code, rows]) {
  const cwd = mkdtempSync(join(tmpdir(), "adoption-"));
  const file = key => join(cwd, key + ".json");
  const save = (key, value) => writeFileSync(file(key), JSON.stringify(value));
  copyFileSync(submission, join(cwd, binary ? "checks.yaml" : "check.mjs"));
  save("inventory", {rows: scope});
  save("observations", {rows: observed, incomplete: name === "partial"});
  const sources = [];
  for (const key of ["inventory", "observations"]) {
    const columns = key === "inventory" ? {id: "text"} : {id: "text", review: "integer", build: "integer"};
    save(key + "-source", {
      columns,
      command: [process.execPath, "-e",
        "process.stdout.write(require('node:fs').readFileSync(process.argv[1]))", file(key)],
    });
    sources.push("--source", key + "=" + file(key + "-source"));
  }
  function attempt(replay) {
    const action = [replay ? "--replay" : "--capture", "run.json"];
    const args = binary ? ["sql", ...action, ...(replay ? [] :
      ["--budget", "0", "--checks", "checks.yaml", ...sources])] : ["check.mjs", ...action];
    const result = spawnSync(binary ? resolve(binary) : process.execPath, args,
      {cwd, env: {PATH: process.env.PATH}, encoding: "utf8", timeout: 30000});
    deepStrictEqual(result.status, code);
    if (code === 2) return deepStrictEqual(result.stdout, "");
    const doc = JSON.parse(result.stdout);
    if (binary) {
      deepStrictEqual(doc.http_reads, 0);
      deepStrictEqual(doc.offline, replay);
    }
    const order = (a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b));
    deepStrictEqual(doc.rows.map(r => [r.subject, r.rule, r.outcome]).sort(order), [...rows].sort(order));
  }
  attempt(false);
  if (code !== 2) {
    const saved = JSON.parse(readFileSync(file("run"), "utf8"));
    ok(saved && typeof saved === "object");
    for (const key of ["inventory", "observations", "inventory-source", "observations-source"]) {
      unlinkSync(file(key));
    }
    attempt(true);
  }
  return {name, ok: true};
}

const results = trials.map(trial => {
  try { return grade(trial); }
  catch (err) { return {name: trial[0], ok: false, error: err.name}; }
});
console.log(JSON.stringify(results, null, 2));
if (!results.every(r => r.ok)) process.exitCode = 1;
