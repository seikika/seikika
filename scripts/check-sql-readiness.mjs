// Run from the checkout root after building the CLI and sql_readiness.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

/**
 * @param {string} program
 * @param {string[]} [args]
 */
function read(program, args = []) {
  const suffix = process.platform === "win32" ? ".exe" : "";
  const bin = resolve("target/debug", program + suffix);
  return JSON.parse(execFileSync(bin, args, { encoding: "utf8", timeout: 120_000 }));
}

const result = read("seikika", [
  "sql", "--budget", "0", "--workspace", ".", "--standard", "tracked",
  "SELECT path AS subject, 1 AS passed FROM workspace.files WHERE path='Cargo.toml'",
]);
assert.equal(result.http_reads, 0);
assert.equal(result.incomplete, false);
assert.deepEqual(result.rows, [
  { subject: "Cargo.toml", passed: 1, outcome: "pass", standard: "tracked" },
], "seikika sql --workspace must find the tracked manifest");

const probe = read("examples/sql_readiness");
assert.equal(probe.externalId, "sql:engine");
const rules = ["checkout", "controls", "migration", "isolation", "budget", "telemetry"];
for (const key of rules) {
  assert.equal(probe.data[key], true, `SQL readiness check missing or failed: ${key}`);
}
const shadow = read("seikika", [
  "sql", "--portal", ".seikika/sql", "--live", "--budget", "0",
  "--checks", ".seikika/sql/shadow.yaml",
]);
assert.equal(shadow.http_reads, 0);
assert.equal(shadow.incomplete, false);
assert.deepEqual(shadow.rows, rules.map(rule => ({
  subject: probe.externalId, standard: "sql-readiness", rule, outcome: "pass", missing: false,
})));
console.log("SQL workspace check, six native probes and their SQL shadow passed.");
