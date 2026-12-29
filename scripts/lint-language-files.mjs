// The native linters use Git's tracked and nonignored inventory, including local additions.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { lstat, readFile, realpath, writeFile } from "node:fs/promises";
import { relative, resolve } from "node:path";
import { ESLint } from "eslint";
import { NpmPackageJsonLint } from "npm-package-json-lint";
import stylelint from "stylelint";

/** @param {string[]} pathspecs */
async function files(pathspecs) {
  const raw = execFileSync("git", [
    "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...pathspecs,
  ], { encoding: "utf8" });
  const result = [];
  for (const path of new Set(raw.split("\0").filter(Boolean))) {
    try {
      if ((await lstat(path)).isFile() && await realpath(path) === resolve(path)) result.push(path);
    } catch (error) {
      if (!(error instanceof Error) || !("code" in error) ||
          error.code !== "ENOENT" && error.code !== "ENOTDIR") throw error;
    }
  }
  return result.sort();
}

// The optional receipt comes from each engine's result rows, including ignored inputs.
const receipt = process.env.SEIKIKA_LANGUAGE_RESULTS;
const cssSubjects = [];
const manifestSubjects = [];
const styles = await files(["*.css"]);
for (const path of styles) {
  const result = await stylelint.lint({
    code: await readFile(path, "utf8"), codeFilename: path, formatter: "string",
  });
  if (receipt) {
    const [row] = result.results;
    assert.equal(result.results.length, 1);
    assert.ok(row.source);
    assert.equal(resolve(row.source), resolve(path));
    const rules = [...new Set(row.warnings.map(warning => warning.rule))].sort();
    const state = row.ignored ? "skipped" : rules.length ? "findings" : "evaluated";
    cssSubjects.push(state === "findings" ? { path, state, rules } : { path, state });
  }
  if (result.report) process.stderr.write(result.report);
  if (result.errored) process.exitCode = 1;
}
console.log(`Stylelint checked ${styles.length} standalone CSS files.`);

// The two experiment families contain frozen third-party scaffolds. The template's manifest holds
// placeholders until an action renders it; examples/create-service/acceptance.mjs tests the result.
const manifests = await files([
  "package.json", "*/package.json",
  ":(exclude)experiments/connector-ab/**", ":(exclude)experiments/connector-repair-ab/**",
  ":(exclude)examples/create-service/template/**", ":(exclude)examples/backstage-templates/templates/**",
]);
if (manifests.length) {
  const result = new NpmPackageJsonLint({
    patterns: manifests.map(path => "./" + path),
    config: JSON.parse(await readFile(".npmpackagejsonlintrc.json", "utf8")),
  }).lint();
  assert.deepEqual(result.results.map(row => relative(".", row.filePath)).sort(), manifests);
  assert.equal(result.ignoreCount, 0);
  for (const row of result.results) {
    if (receipt) {
      const path = relative(".", row.filePath);
      const rules = [...new Set(row.issues.map(issue => issue.lintId))].sort();
      manifestSubjects.push(rules.length ? { path, state: "findings", rules } : { path, state: "evaluated" });
    }
    for (const issue of row.issues) {
      console.error(`${relative(".", row.filePath)}: ${issue.lintId} — ${issue.lintMessage}`);
    }
  }
  if (result.errorCount || result.warningCount) process.exitCode = 1;
}
console.log(`npm-package-json-lint checked ${manifests.length} maintained manifests.`);

// Each engine writes outcomes only for the files it actually processed.
/**
 * @param {string[]} scripts
 * @param {ESLint.Options} options
 * @param {Record<string, Record<string, {count: number}>>} suppressions
 * @param {string} label
 */
async function lintScripts(scripts, options, suppressions, label) {
  const eslint = new ESLint(options);
  const subjects = [];
  const linted = [];
  for (const path of scripts) {
    if (await eslint.isPathIgnored(path)) subjects.push({ path, state: "skipped" });
    else linted.push(path);
  }
  const results = linted.length ? await eslint.lintFiles(linted) : [];
  assert.deepEqual(results.map(row => relative(".", row.filePath)).sort(), linted);
  const stale = [];
  for (const row of results) {
    const path = relative(".", row.filePath);
    for (const [rule, { count }] of Object.entries(suppressions[path] ?? {})) {
      const found = row.messages.filter(message => message.ruleId === rule).length
        + row.suppressedMessages.filter(message => message.ruleId === rule
          && message.suppressions.some(suppression => suppression.kind === "file")).length;
      if (found < count) stale.push(`${path}: ${rule} (${count} suppressed, ${found} found)`);
    }
    if (receipt) {
      const rules = [...new Set(row.messages.map(message => message.ruleId ?? "parse"))].sort();
      const state = row.fatalErrorCount ? "error" : rules.length ? "findings" : "evaluated";
      subjects.push(state === "findings" ? { path, state, rules } : { path, state });
    }
  }
  const report = await (await eslint.loadFormatter("stylish")).format(results);
  if (report) process.stderr.write(report);
  if (results.some(row => row.errorCount || row.warningCount)) process.exitCode = 1;
  if (stale.length) {
    console.error(`Suppressions that no longer occur; run \`pnpm lint:js --prune-suppressions\`:\n  ${stale.join("\n  ")}`);
    process.exitCode = 1;
  }
  console.log(`ESLint checked ${linted.length} ${label}.`);
  return subjects;
}

// Only the npm workspace uses the root config and its suppression policy.
const suppressions = await readFile("eslint-suppressions.json", "utf8").then(JSON.parse, error => {
  if (error.code === "ENOENT") return {};
  throw error;
});
const scriptSubjects = await lintScripts(
  await files(["npm/*.js", "npm/*.mjs", "npm/*.ts", "npm/*.mts", "npm/*.vue"]),
  { applySuppressions: true }, suppressions, "npm workspace scripts and components");
const moduleSubjects = await lintScripts(
  await files([":(glob)scripts/*.mjs", ":(glob)scripts/*.mts", ":(exclude,glob)scripts/*.d.mts"]),
  { overrideConfigFile: "scripts/eslint.checks.mjs" }, {}, "maintainer modules");

if (receipt) {
  const runs = [];
  for (const [capability, engine, subjects, id = engine] of [
    ["stylesheet-lint", "stylelint", cssSubjects],
    ["manifest-lint", "npm-package-json-lint", manifestSubjects],
    ["frontend-lint", "eslint", scriptSubjects],
    ["script-lint", "eslint", moduleSubjects, "eslint-scripts"],
  ]) {
    const { version } = JSON.parse(await readFile(`node_modules/${engine}/package.json`, "utf8"));
    runs.push({ id, team: "maintainers", capability, provider: "direct", engine,
      providerVersion: version, engineVersion: version, scope: "full", status: "completed",
      source: { kind: "outcomes", subjects } });
  }
  await writeFile(receipt, JSON.stringify(runs));
}
