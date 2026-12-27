import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { compareCase, firstDifference, summarize, withoutDetails } from "./compare.mjs";

const file = (path, sha256 = "a", mode = "644") => ({ path, sha256, mode, bytes: 1 });
const result = (change = {}) => ({
  status: "ok", error: null, output: { links: [{ url: "https://github.com/acme/x" }] },
  steps: [{ id: "fetch", action: "fetch:template", status: "run" }, { id: "publish", action: "publish:github", status: "run", input: { a: 1 } }],
  workspace: [file("README.md"), file("run.sh", "b", "755")],
  operations: [{ step: "publish", action: "publish:github", input: { repoUrl: "x", n: 1 }, files: [file("README.md")] }],
  ...change,
});
const category = (change, base) => compareCase(result(base), result(change)).category;

test("equal results are the same, whatever the order of keys or files", () => {
  assert.equal(category({}), "same");
  assert.equal(category({ workspace: result().workspace.toReversed() }), "same");
  assert.equal(category({ operations: [{ ...result().operations[0], input: { n: 1, repoUrl: "x" } }] }), "same");
});

test("each kind of difference has its category", () => {
  assert.equal(category({ steps: [{ ...result().steps[0], status: "skipped" }, result().steps[1]] }), "steps");
  assert.equal(category({ workspace: [file("README.md")] }), "workspace:missing-file");
  assert.equal(category({ workspace: [...result().workspace, file("z")] }), "workspace:extra-file");
  assert.equal(category({ workspace: [file("README.md", "c"), result().workspace[1]] }), "workspace:content");
  assert.equal(category({ workspace: [file("README.md"), file("run.sh", "b")] }), "workspace:mode");
  assert.equal(category({ workspace: [{ path: "README.md", link: "x" }, result().workspace[1]] }), "workspace:link");
  assert.equal(category({ operations: [] }), "operation:sequence");
  assert.equal(category({ operations: [{ ...result().operations[0], input: { repoUrl: "y", n: 1 } }] }), "operation:input");
  assert.equal(category({ operations: [{ ...result().operations[0], input: { repoUrl: "x", n: "1" } }] }), "operation:input");
  assert.equal(category({ operations: [{ ...result().operations[0], files: [] }] }), "operation:files:missing-file");
  assert.equal(category({ output: {} }), "output");
  assert.equal(category({ status: "failed", error: "no" }), "status:failed");
  assert.deepEqual(compareCase(result(), result({ status: "unsupported", reasons: ["each"] })), { verdict: "different", category: "unsupported", difference: { reasons: ["each"] } });
  assert.equal(compareCase(result(), undefined).category, "missing-result");
});

test("a deleted file is not an empty one", () => {
  const operation = (files) => ({ operations: [{ ...result().operations[0], files }] });
  assert.equal(category(operation([file("old")]), operation([{ path: "old", deleted: true }])), "operation:files:deleted");
});

test("when Backstage does not succeed, success is the difference", () => {
  for (const status of ["failed", "refused"]) {
    assert.equal(compareCase(result({ status }), result()).category, "accepts-what-backstage-rejects");
    assert.equal(compareCase(result({ status }), result({ status: "refused" })).verdict, "same");
  }
  for (const status of ["needs-source", "inputs-failed", "harness"]) assert.equal(compareCase(result({ status }), result()).verdict, "excluded");
});

test("the first difference names its place", () => {
  assert.deepEqual(firstDifference({ a: [1, { b: 2 }] }, { a: [1, { b: 3 }] }), { path: "a[1].b", backstage: 2, seikika: 3 });
  assert.equal(firstDifference({ a: null }, { a: null }), undefined);
});

test("each repository weighs one, and Backstage's own failures never count as compatible", () => {
  const row = (id, repo, verdict, more = {}) => ({ id, repo, set: "full", actions: ["fetch:template"], verdict, category: verdict, backstage: "ok", ...more });
  const summary = summarize([
    row("1", "a/a", "same"), row("2", "a/a", "same"), row("3", "a/a", "same"),
    row("4", "b/b", "same"), row("4", "b/b", "different", { set: "minimal" }),
    row("5", "c/c", "same", { backstage: "failed" }), row("6", "d/d", "excluded", { backstage: "needs-source" }),
  ]);
  assert.equal(summary.repositoryWeighted.share, 0.5);
  assert.deepEqual(summary.templates, { same: 3, total: 4, share: 0.75 });
  assert.deepEqual(summary.cases, { same: 4, total: 5, share: 0.8 });
  assert.equal(summary.backstageDidNotSucceed.total, 1);
  assert.deepEqual(Object.keys(withoutDetails(summary)), ["repositoryWeighted", "templates", "cases", "backstageDidNotSucceed", "excluded"]);
});

test("the command separates an equal result, a near miss and broken input, and withholds the held half", (t) => {
  const root = mkdtempSync(join(tmpdir(), "compare-"));
  t.after(() => rmSync(root, { recursive: true }));
  const write = (directory, id, value) => {
    mkdirSync(join(root, directory, "cases"), { recursive: true });
    writeFileSync(join(root, directory, "cases", `${id}.full.json`), typeof value === "string" ? value : JSON.stringify(value));
  };
  const corpus = join(root, "corpus.json");
  writeFileSync(corpus, JSON.stringify([{ id: "1", half: "dev", repo: "a/a", path: "t.yaml" }, { id: "2", half: "held", repo: "b/b", path: "u.yaml" }]));
  const near = result({ workspace: [file("README.md", "A"), file("run.sh", "b", "755")] });
  for (const id of ["1", "2"]) {
    write("backstage", id, result());
    write("equal", id, result());
    write("near", id, near);
    write("broken", id, "{");
  }
  const run = (directory, half, ...more) => spawnSync(process.execPath, [join(import.meta.dirname, "compare.mjs"), "--backstage", join(root, "backstage"),
    "--seikika", join(root, directory), "--corpus", corpus, "--half", half, "--list", ...more], { encoding: "utf8" });
  assert.match(run("equal", "dev").stdout, /"share": 1/);
  assert.match(run("equal", "dev").stdout, /"not-run": 1/);
  const missed = run("near", "dev");
  assert.match(missed.stdout, /"share": 0/);
  assert.match(missed.stdout, /workspace:content/);
  assert.notEqual(run("broken", "dev").status, 0);
  assert.notEqual(run("equal", "both").status, 0);
  const held = run("near", "held");
  assert.match(held.stdout, /"share": 0/);
  assert.doesNotMatch(held.stdout, /workspace|b\/b|u\.yaml|categories|actions/);
  assert.match(run("near", "held", "--after-freeze").stdout, /workspace:content/);
});
