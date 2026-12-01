// Both native linters use Git's tracked and nonignored inventory, including local additions.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { lstat, readFile, realpath } from "node:fs/promises";
import { relative, resolve } from "node:path";
import { NpmPackageJsonLint } from "npm-package-json-lint";
import stylelint from "stylelint";

async function files(pathspecs) {
  const raw = execFileSync("git", [
    "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...pathspecs,
  ], { encoding: "utf8" });
  const result = [];
  for (const path of new Set(raw.split("\0").filter(Boolean))) {
    try {
      if ((await lstat(path)).isFile() && await realpath(path) === resolve(path)) result.push(path);
    } catch (error) {
      if (error.code !== "ENOENT" && error.code !== "ENOTDIR") throw error;
    }
  }
  return result.sort();
}

const styles = await files(["*.css"]);
for (const path of styles) {
  const result = await stylelint.lint({
    code: await readFile(path, "utf8"), codeFilename: path, formatter: "string",
  });
  if (result.report) process.stderr.write(result.report);
  if (result.errored) process.exitCode = 1;
}
console.log(`Stylelint checked ${styles.length} standalone CSS files.`);

// The two experiment families contain frozen third-party scaffolds.
const manifests = await files([
  "package.json", "*/package.json",
  ":(exclude)experiments/connector-ab/**", ":(exclude)experiments/connector-repair-ab/**",
]);
if (manifests.length) {
  const result = new NpmPackageJsonLint({
    patterns: manifests.map(path => "./" + path),
    config: JSON.parse(await readFile(".npmpackagejsonlintrc.json", "utf8")),
  }).lint();
  assert.deepEqual(result.results.map(row => relative(".", row.filePath)).sort(), manifests);
  assert.equal(result.ignoreCount, 0);
  for (const row of result.results) {
    for (const issue of row.issues) {
      console.error(`${relative(".", row.filePath)}: ${issue.lintId} — ${issue.lintMessage}`);
    }
  }
  if (result.errorCount || result.warningCount) process.exitCode = 1;
}
console.log(`npm-package-json-lint checked ${manifests.length} maintained manifests.`);
